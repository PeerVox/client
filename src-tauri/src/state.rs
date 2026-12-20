use crate::model::{AuthResult, PublicSpace, PublicUser};
use bs_core::Stores;
use bs_protocol::{ClientEvent, Ready, Secret, ServerEvent};
use bs_transport::{spawn_ws, ConnState, HttpClient, WsConfig, WsHandle, WsMessage};
use serde::Serialize;
use std::{collections::HashMap, path::PathBuf, sync::Arc, time::Duration};
use tauri::{AppHandle, Emitter};
use tokio::sync::{mpsc, Mutex};
use tokio_util::sync::CancellationToken;
use url::Url;

const USER_AGENT: &str = "backspace-client-tauri/0.1.0";
const RESTORE_TIMEOUT: Duration = Duration::from_secs(12);

#[derive(Default)]
pub struct BackendState {
    sessions: Mutex<HashMap<String, Arc<LiveSession>>>,
    origin_file: PathBuf,
}

pub struct LiveSession {
    pub origin: String,
    pub user: PublicUser,
    pub(crate) ready_extra: serde_json::Map<String, serde_json::Value>,
    pub stores: Stores,
    pub http: HttpClient,
    pub outbound: mpsc::Sender<ClientEvent>,
    cancel: CancellationToken,
}

impl LiveSession {
    pub fn close(&self) {
        self.cancel.cancel();
    }

    pub fn auth_result(&self) -> AuthResult {
        AuthResult {
            origin: self.origin.clone(),
            user: self.user.clone(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSnapshot {
    pub origin: String,
    pub user: PublicUser,
    pub spaces: Vec<PublicSpace>,
    #[serde(flatten)]
    pub extra: serde_json::Map<String, serde_json::Value>,
}

impl BackendState {
    pub fn new(origin_file: PathBuf) -> Self {
        Self {
            sessions: Mutex::default(),
            origin_file,
        }
    }

    pub async fn get_session(&self, origin: &str) -> Result<Arc<LiveSession>, String> {
        self.sessions
            .lock()
            .await
            .get(origin)
            .cloned()
            .ok_or_else(|| "Aucune session ouverte pour cette instance".to_owned())
    }

    pub async fn session_result(&self, origin: &str) -> Option<AuthResult> {
        self.sessions
            .lock()
            .await
            .get(origin)
            .map(|session| session.auth_result())
    }

    pub async fn install(&self, session: LiveSession) {
        let session = Arc::new(session);
        if let Some(previous) = self
            .sessions
            .lock()
            .await
            .insert(session.origin.clone(), session.clone())
        {
            previous.close();
        }
    }

    pub async fn remove(&self, origin: &str) {
        if let Some(session) = self.sessions.lock().await.remove(origin) {
            session.close();
        }
    }
}

#[derive(Debug)]
pub enum SessionOpenError {
    AuthRejected,
    Failed,
}

pub async fn open_session(
    app: &AppHandle,
    origin: String,
    token: Secret<String>,
) -> Result<(LiveSession, SessionSnapshot), SessionOpenError> {
    let mut ws_url = Url::parse(&origin).map_err(|_| SessionOpenError::Failed)?;
    ws_url
        .set_scheme(if ws_url.scheme() == "https" {
            "wss"
        } else {
            "ws"
        })
        .map_err(|_| SessionOpenError::Failed)?;
    ws_url.set_path("/ws");

    let mut config = WsConfig::new(ws_url);
    config.auth_timeout = Duration::from_secs(10);
    let mut handle = spawn_ws(config, token.clone());
    let cancel = handle.cancel.clone();
    let ready = wait_for_ready(&mut handle)
        .await
        .inspect_err(|_| cancel.cancel())?;

    let stores = Stores::new();
    stores.ingest_ready(&ready);
    let user = PublicUser::from(&ready.user);
    let snapshot = SessionSnapshot {
        origin: origin.clone(),
        user: user.clone(),
        spaces: stores
            .spaces
            .list()
            .into_iter()
            .map(PublicSpace::from)
            .collect(),
        extra: ready.extra.clone(),
    };
    let http = match HttpClient::new(&origin, USER_AGENT) {
        Ok(http) => http.with_token(token),
        Err(_) => {
            cancel.cancel();
            return Err(SessionOpenError::Failed);
        }
    };
    let outbound = handle.outbound.clone();
    let session = LiveSession {
        origin: origin.clone(),
        user,
        ready_extra: ready.extra.clone(),
        stores: stores.clone(),
        http,
        outbound,
        cancel,
    };
    forward_ws_events(app.clone(), origin, stores, handle);
    Ok((session, snapshot))
}

async fn wait_for_ready(handle: &mut WsHandle) -> Result<Box<Ready>, SessionOpenError> {
    let result = tokio::time::timeout(RESTORE_TIMEOUT, async {
        loop {
            tokio::select! {
                event = handle.events.recv() => match event {
                    Some(WsMessage::Ready(ready)) => return Ok(ready),
                    Some(WsMessage::Event(_)) => {},
                    None => return Err(SessionOpenError::Failed),
                },
                changed = handle.state.changed() => {
                    if changed.is_err() {
                        return Err(SessionOpenError::Failed);
                    }
                    if matches!(&*handle.state.borrow(), ConnState::Closed(bs_transport::CloseReason::AuthFailed(_))) {
                        return Err(SessionOpenError::AuthRejected);
                    }
                }
            }
        }
    })
    .await;
    result.unwrap_or(Err(SessionOpenError::Failed))
}

fn forward_ws_events(app: AppHandle, origin: String, stores: Stores, handle: WsHandle) {
    let mut events = handle.events;
    tauri::async_runtime::spawn(async move {
        while let Some(message) = events.recv().await {
            let payload = match message {
                WsMessage::Ready(ready) => {
                    stores.ingest_ready(&ready);
                    let snapshot = SessionSnapshot {
                        origin: origin.clone(),
                        user: PublicUser::from(&ready.user),
                        spaces: stores
                            .spaces
                            .list()
                            .into_iter()
                            .map(PublicSpace::from)
                            .collect(),
                        extra: ready.extra.clone(),
                    };
                    serde_json::to_value(snapshot).ok()
                }
                WsMessage::Event(mut value) => {
                    if let Ok(event) = serde_json::from_value::<ServerEvent>(value.clone()) {
                        stores.apply_event(&event);
                    }
                    redact_secrets(&mut value);
                    Some(serde_json::json!({"origin": origin, "event": value}))
                }
            };
            if let Some(payload) = payload {
                let name = match payload.get("event") {
                    Some(_) => "backspace://session-event",
                    None => "backspace://session-ready",
                };
                let _ = app.emit(name, payload);
            }
        }
    });
}

fn redact_secrets(value: &mut serde_json::Value) {
    match value {
        serde_json::Value::Object(object) => {
            object.retain(|key, _| {
                let key = key.to_ascii_lowercase();
                !["token", "password", "authorization", "secret"]
                    .iter()
                    .any(|sensitive| key.contains(sensitive))
            });
            for child in object.values_mut() {
                redact_secrets(child);
            }
        }
        serde_json::Value::Array(items) => {
            for item in items {
                redact_secrets(item);
            }
        }
        _ => {}
    }
}

pub async fn save_origin(state: &BackendState, origin: &str) -> Result<(), String> {
    let path = state.origin_file.clone();
    let origin = origin.to_owned();
    tokio::task::spawn_blocking(move || {
        let parent = path
            .parent()
            .ok_or_else(|| std::io::Error::other("chemin de configuration invalide"))?;
        std::fs::create_dir_all(parent)?;
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_err(std::io::Error::other)?
            .as_nanos();
        let temp = path.with_extension(format!("tmp-{}-{nonce}", std::process::id()));
        std::fs::write(&temp, origin.as_bytes())?;
        std::fs::rename(temp, path)
    })
    .await
    .map_err(|_| "Écriture de la configuration interrompue".to_owned())?
    .map_err(|_| "Impossible d'enregistrer l'instance".to_owned())
}

pub async fn clear_saved_origin(state: &BackendState) {
    let path = state.origin_file.clone();
    let _ = tokio::task::spawn_blocking(move || std::fs::remove_file(path)).await;
}

pub async fn load_saved_origin(state: &BackendState) -> Option<String> {
    let path = state.origin_file.clone();
    tokio::task::spawn_blocking(move || std::fs::read_to_string(path).ok())
        .await
        .ok()
        .flatten()
}

pub fn safe_transport_error(error: &bs_transport::TransportError) -> String {
    use bs_transport::TransportError;
    match error {
        TransportError::Api { status, .. } => format!("Erreur serveur {status}"),
        TransportError::RateLimited { retry_after } => {
            format!("Trop de requêtes; réessayez dans {retry_after} secondes")
        }
        TransportError::Timeout => "Délai de connexion dépassé".into(),
        _ => "Échec de la communication avec l'instance".into(),
    }
}

pub async fn ensure_keyring() -> Result<(), String> {
    tokio::task::spawn_blocking(bs_secrets::init_default_store)
        .await
        .map_err(|_| "Initialisation du trousseau interrompue".to_owned())?
        .map(|_| ())
        .map_err(|_| "Trousseau sécurisé indisponible sur cet appareil".to_owned())
}

pub async fn store_token(origin: String, token: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || bs_secrets::store_token(&origin, &token))
        .await
        .map_err(|_| "Écriture du trousseau interrompue".to_owned())?
        .map_err(|_| "Trousseau sécurisé indisponible sur cet appareil".to_owned())
}

pub async fn get_token(origin: String) -> Result<Option<String>, String> {
    tokio::task::spawn_blocking(move || bs_secrets::get_token(&origin))
        .await
        .map_err(|_| "Lecture du trousseau interrompue".to_owned())?
        .map_err(|_| "Trousseau sécurisé indisponible sur cet appareil".to_owned())
}

pub async fn delete_token(origin: String) -> Result<(), String> {
    tokio::task::spawn_blocking(move || bs_secrets::delete_token(&origin))
        .await
        .map_err(|_| "Suppression du trousseau interrompue".to_owned())?
        .map_err(|_| "Impossible de supprimer le jeton du trousseau".to_owned())
}

pub fn emit_session_restored(app: &AppHandle, snapshot: &SessionSnapshot) {
    let _ = app.emit("backspace://session-restored", snapshot);
}

pub fn emit_restore_unavailable(app: &AppHandle) {
    let _ = app.emit(
        "backspace://session-restore-unavailable",
        "La session précédente n'a pas pu être restaurée",
    );
}

#[cfg(test)]
mod tests {
    use super::SessionSnapshot;
    use crate::model::PublicUser;
    use serde_json::json;

    #[test]
    fn snapshot_aplatit_les_champs_ready_additifs() {
        let snapshot = SessionSnapshot {
            origin: "https://example.test".into(),
            user: PublicUser {
                id: "1".into(),
                username: "alice".into(),
                display_name: None,
                avatar: None,
                avatar_color: None,
                accent_color: None,
                status: "online".into(),
                custom_status: None,
                is_admin: false,
            },
            spaces: Vec::new(),
            extra: serde_json::from_value(json!({
                "supportsPins": true,
                "voiceUserStates": {
                    "2": {
                        "isMuted": false,
                        "isDeafened": false,
                        "isCameraOn": false,
                        "isScreenSharing": false,
                        "isAfk": true
                    }
                }
            }))
            .unwrap(),
        };

        let value = serde_json::to_value(snapshot).unwrap();
        assert_eq!(value["origin"], "https://example.test");
        assert_eq!(value["supportsPins"], true);
        assert_eq!(value["voiceUserStates"]["2"]["isAfk"], true);
    }
}
