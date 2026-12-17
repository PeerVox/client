//! Commande `chat` : connexion WS, alimentation des stores, fenêtre Iced.
use anyhow::{bail, Context, Result};
use bs_core::{message_from_wire, Auth, Backend, BoxFut, Message, Origin, Stores, PAGE_SIZE};
use bs_protocol::{ClientEvent, Secret, ServerEvent, Snowflake};
use bs_transport::{spawn_ws, ConnState, HttpClient, WsConfig, WsMessage};
use std::{sync::Arc, time::Duration};
use tokio::sync::mpsc;
use tokio_util::sync::CancellationToken;

/// Adaptateur `Backend` (port de `core`) au-dessus de `transport`.
pub struct TransportBackend {
    http: HttpClient,
    out: mpsc::Sender<ClientEvent>,
}

impl TransportBackend {
    pub fn new(http: HttpClient, out: mpsc::Sender<ClientEvent>) -> Self {
        Self { http, out }
    }
}

fn to_message(m: &bs_protocol::MessageWithUser) -> Result<Message, String> {
    message_from_wire(m).ok_or_else(|| "message invalide (identifiant non numérique)".to_string())
}

impl Backend for TransportBackend {
    fn send_message(&self, channel: Snowflake, content: String) -> BoxFut<Result<Message, String>> {
        let http = self.http.clone();
        Box::pin(async move {
            let m = http
                .send_message(&channel.to_string(), &content)
                .await
                .map_err(|e| crate::i18n::describe(&e))?;
            to_message(&m)
        })
    }

    fn load_messages(
        &self,
        channel: Snowflake,
        before: Option<Snowflake>,
    ) -> BoxFut<Result<Vec<Message>, String>> {
        let http = self.http.clone();
        Box::pin(async move {
            let before = before.map(|b| b.to_string());
            let page = http
                .list_messages(&channel.to_string(), before.as_deref(), Some(PAGE_SIZE))
                .await
                .map_err(|e| crate::i18n::describe(&e))?;
            // Un élément illisible est ignoré plutôt que de perdre toute la page.
            Ok(page.iter().filter_map(|m| to_message(m).ok()).collect())
        })
    }

    fn load_around(
        &self,
        channel: Snowflake,
        message: Snowflake,
    ) -> BoxFut<Result<Vec<Message>, String>> {
        let http = self.http.clone();
        Box::pin(async move {
            let win = http
                .messages_around(&channel.to_string(), &message.to_string(), Some(PAGE_SIZE))
                .await
                .map_err(|e| crate::i18n::describe(&e))?;
            Ok(win.iter().filter_map(|m| to_message(m).ok()).collect())
        })
    }

    fn ack(&self, channel: Snowflake, message: Snowflake) {
        let _ = self.out.try_send(ClientEvent::ChannelAck {
            channel_id: channel.to_string(),
            message_id: message.to_string(),
        });
    }
}

/// Connexion + premier `ready` ; retourne l'application prête à être lancée
/// et un jeton d'annulation de la tâche WS.
pub async fn prepare(
    origin: Origin,
    token: String,
) -> Result<(bs_ui::app::App, CancellationToken)> {
    let mut url = url::Url::parse(origin.as_str())?;
    url.set_scheme(if url.scheme() == "https" { "wss" } else { "ws" })
        .map_err(|_| anyhow::anyhow!("Schéma WS invalide"))?;
    url.set_path("/ws");

    let mut ws = spawn_ws(WsConfig::new(url), Secret::new(token.clone()));
    let stores = Stores::new();
    let ready = loop {
        tokio::select! {
            msg = ws.events.recv() => match msg {
                Some(WsMessage::Ready(r)) => break r,
                Some(WsMessage::Event(_)) => {}
                None => bail!("Connexion WS fermée avant ready"),
            },
            _ = ws.state.changed() => {
                if let ConnState::Closed(reason) = ws.state.borrow().clone() {
                    bail!("Connexion fermée : {reason:?}");
                }
            }
            _ = tokio::time::sleep(Duration::from_secs(20)) => bail!("Délai dépassé en attendant ready"),
        }
    };
    let skipped = stores.ingest_ready(&ready);
    if skipped > 0 {
        tracing::warn!(skipped, "éléments de ready ignorés (format inconnu)");
    }

    // Les `ready` suivants (reconnexion) remplacent le snapshot ; les autres
    // événements sont appliqués tels quels aux stores partagés avec l'UI.
    let fwd = stores.clone();
    let mut events = ws.events;
    tokio::spawn(async move {
        while let Some(m) = events.recv().await {
            match m {
                WsMessage::Ready(r) => {
                    fwd.ingest_ready(&r);
                }
                WsMessage::Event(v) => {
                    if let Ok(ev) = serde_json::from_value::<ServerEvent>(v) {
                        fwd.apply_event(&ev);
                    }
                }
            }
        }
    });

    let http = HttpClient::new(origin.as_str(), "backspace-client/0.0.1")?
        .with_token(Secret::new(token.clone()));
    let me = Auth {
        token: Secret::new(token),
        user: ready.user.clone(),
        instance: origin,
    };
    let app = bs_ui::app::App {
        state: bs_ui::State::new(stores, Some(me)),
        backend: Arc::new(TransportBackend::new(http, ws.outbound)),
    };
    Ok((app, ws.cancel))
}

/// Point d'entrée synchrone : prépare dans le runtime, puis lance Iced sur le
/// thread appelant, hors `block_on` (Iced crée son propre runtime).
pub fn run_chat(rt: &tokio::runtime::Runtime, instance: &str) -> Result<()> {
    crate::run::require_secure_store()?;
    bs_secrets::init_default_store().context("Keyring indisponible")?;
    let origin = crate::config::Config::from_instance(instance)?.origin;
    let token = bs_secrets::get_token("home")
        .context("Erreur keyring")?
        .ok_or_else(|| anyhow::anyhow!("Aucun token : exécutez backspace login"))?;
    let (app, cancel) = rt.block_on(prepare(origin, token))?;
    let _enter = rt.enter();
    let res = bs_ui::app::run(app);
    cancel.cancel();
    res.map_err(|e| anyhow::anyhow!("Erreur UI : {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use wiremock::{
        matchers::{method, path, query_param},
        Mock, MockServer, ResponseTemplate,
    };

    fn wire(id: &str, ch: &str) -> serde_json::Value {
        serde_json::json!({"id":id,"channelId":ch,"userId":"7","content":"c","createdAt":1})
    }
    fn sf(n: u64) -> Snowflake {
        Snowflake::parse(&n.to_string()).unwrap()
    }

    #[tokio::test]
    async fn backend_send_and_load_convert_and_filter() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/channels/10/messages"))
            .respond_with(ResponseTemplate::new(201).set_body_json(wire("8", "10")))
            .mount(&s)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/channels/10/messages"))
            .and(query_param("before", "50"))
            .and(query_param("limit", "50"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([
                wire("5", "10"),
                wire("pas-un-id", "10"),
                wire("6", "10")
            ])))
            .mount(&s)
            .await;
        let (tx, _rx) = mpsc::channel(4);
        let b = TransportBackend::new(HttpClient::new(&s.uri(), "t").unwrap(), tx);
        assert_eq!(b.send_message(sf(10), "c".into()).await.unwrap().id, sf(8));
        let page = b.load_messages(sf(10), Some(sf(50))).await.unwrap();
        assert_eq!(
            page.iter().map(|m| m.id.as_u64()).collect::<Vec<_>>(),
            [5, 6]
        );
    }

    #[tokio::test]
    async fn backend_error_is_a_readable_string() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .respond_with(ResponseTemplate::new(429).insert_header("Retry-After", "3"))
            .mount(&s)
            .await;
        let (tx, _rx) = mpsc::channel(4);
        let b = TransportBackend::new(HttpClient::new(&s.uri(), "t").unwrap(), tx);
        let e = b.send_message(sf(10), "c".into()).await.unwrap_err();
        assert!(e.contains("3 s"), "{e}"); // identique en fr et en
    }

    #[tokio::test]
    async fn ack_emits_channel_ack_event() {
        let (tx, mut rx) = mpsc::channel(4);
        let b = TransportBackend::new(HttpClient::new("http://127.0.0.1:1", "t").unwrap(), tx);
        b.ack(sf(10), sf(99));
        let ev = rx.recv().await.unwrap();
        assert_eq!(
            serde_json::to_string(&ev).unwrap(),
            r#"{"type":"channel_ack","channelId":"10","messageId":"99"}"#
        );
    }
}
