//! Commande `chat` : connexion WS, alimentation des stores, fenêtre Iced.
use anyhow::{bail, Result};
use bs_core::{
    dm_message_from_wire, message_from_wire, Auth, Backend, BoxFut, Connector, Credentials,
    DmChannel, ExploreEntry, Message, Origin, Session, Stores, PAGE_SIZE,
};
use bs_protocol::{
    ChosenStatus, ClientEvent, CreateDmRequest, CreateGroupDmRequest, GroupDmUserIdentity,
    LoginRequest, RegisterRequest, Secret, ServerEvent, Snowflake, SpaceWire,
};
use bs_transport::{spawn_ws, ConnState, HttpClient, WsConfig, WsMessage};
use std::{sync::Arc, time::Duration};
use tokio::sync::mpsc;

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

fn invalid_message() -> String {
    "message invalide (identifiant non numérique)".to_string()
}

fn to_message(m: &bs_protocol::MessageWithUser) -> Result<Message, String> {
    message_from_wire(m).ok_or_else(invalid_message)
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

    fn send_dm_message(&self, dm: Snowflake, content: String) -> BoxFut<Result<Message, String>> {
        let http = self.http.clone();
        Box::pin(async move {
            let m = http
                .send_dm_message(&dm.to_string(), &content)
                .await
                .map_err(|e| crate::i18n::describe(&e))?;
            dm_message_from_wire(&m).ok_or_else(invalid_message)
        })
    }

    fn load_dm_messages(
        &self,
        dm: Snowflake,
        before: Option<Snowflake>,
    ) -> BoxFut<Result<Vec<Message>, String>> {
        let http = self.http.clone();
        Box::pin(async move {
            let before = before.map(|b| b.to_string());
            let page = http
                .list_dm_messages(&dm.to_string(), before.as_deref(), Some(PAGE_SIZE))
                .await
                .map_err(|e| crate::i18n::describe(&e))?;
            Ok(page.iter().filter_map(dm_message_from_wire).collect())
        })
    }

    fn open_dm(&self, user: Snowflake) -> BoxFut<Result<DmChannel, String>> {
        let http = self.http.clone();
        Box::pin(async move {
            let (w, _created) = http
                .create_dm(&CreateDmRequest {
                    user_id: Some(user.to_string()),
                    ..Default::default()
                })
                .await
                .map_err(|e| crate::i18n::describe(&e))?;
            bs_core::dm_channel_from_wire(&w)
                .ok_or_else(|| "conversation invalide (identifiant non numérique)".to_string())
        })
    }

    fn create_invite(&self, space: Snowflake) -> BoxFut<Result<String, String>> {
        let http = self.http.clone();
        Box::pin(async move {
            http.create_invite(&space.to_string())
                .await
                .map_err(|e| crate::i18n::describe(&e))
        })
    }

    fn join_by_code(&self, code: String) -> BoxFut<Result<SpaceWire, String>> {
        let http = self.http.clone();
        Box::pin(async move {
            // La réponse de `join` ne porte pas les canaux : on relit l'espace complet.
            let joined = http
                .join_by_code(&code)
                .await
                .map_err(|e| crate::i18n::describe(&e))?;
            http.get_space(&joined.id)
                .await
                .map_err(|e| crate::i18n::describe(&e))
        })
    }

    fn public_join(&self, space: Snowflake) -> BoxFut<Result<SpaceWire, String>> {
        let http = self.http.clone();
        Box::pin(async move {
            http.public_join(&space.to_string())
                .await
                .map_err(|e| crate::i18n::describe(&e))
        })
    }

    fn explore(&self, query: String) -> BoxFut<Result<Vec<ExploreEntry>, String>> {
        let http = self.http.clone();
        Box::pin(async move {
            let r = http
                .explore_spaces(&query, Some(50), None)
                .await
                .map_err(|e| crate::i18n::describe(&e))?;
            Ok(r.spaces
                .iter()
                .filter_map(|s| {
                    Some(ExploreEntry {
                        id: s.id.parse().ok()?,
                        name: s.name.clone(),
                        members: s.member_count,
                        visibility: s.visibility.clone(),
                        joined: s.joined,
                    })
                })
                .collect())
        })
    }

    fn create_group_dm(&self, users: Vec<Snowflake>) -> BoxFut<Result<DmChannel, String>> {
        let http = self.http.clone();
        Box::pin(async move {
            let req = CreateGroupDmRequest {
                users: users
                    .iter()
                    .map(|u| GroupDmUserIdentity {
                        id: u.to_string(),
                        home_user_id: None,
                        home_instance: None,
                    })
                    .collect(),
                from_dm_channel_id: None,
            };
            let w = http
                .create_group_dm(&req)
                .await
                .map_err(|e| crate::i18n::describe(&e))?;
            bs_core::dm_channel_from_wire(&w)
                .ok_or_else(|| "conversation invalide (identifiant non numérique)".to_string())
        })
    }

    fn set_status(&self, status: ChosenStatus) -> BoxFut<Result<(), String>> {
        let http = self.http.clone();
        Box::pin(async move {
            http.set_status(status)
                .await
                .map_err(|e| crate::i18n::describe(&e))
        })
    }

    fn send_event(&self, event: ClientEvent) -> Result<(), String> {
        self.out
            .try_send(event)
            .map_err(|_| "connexion indisponible : action non envoyée".to_string())
    }

    /// Le moteur LiveKit (`bs-media`, feature `sdk`) n'est pas branché dans ce binaire.
    fn media_available(&self) -> bool {
        false
    }

    fn ack(&self, channel: Snowflake, message: Snowflake) {
        let _ = self.out.try_send(ClientEvent::ChannelAck {
            channel_id: channel.to_string(),
            message_id: message.to_string(),
        });
    }
}

/// Attend le premier `ready` (échec : fermeture, délai de 20 s).
async fn wait_ready(ws: &mut bs_transport::WsHandle) -> Result<Box<bs_protocol::Ready>> {
    loop {
        tokio::select! {
            msg = ws.events.recv() => match msg {
                Some(WsMessage::Ready(r)) => return Ok(r),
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
    }
}

/// Connexion WS + premier `ready` : retourne la session (stores alimentés en continu,
/// port réseau authentifié, fermeture de la connexion). Le jeton reste en mémoire.
pub async fn establish(origin: Origin, token: String) -> Result<Session> {
    let mut url = url::Url::parse(origin.as_str())?;
    url.set_scheme(if url.scheme() == "https" { "wss" } else { "ws" })
        .map_err(|_| anyhow::anyhow!("Schéma WS invalide"))?;
    url.set_path("/ws");

    let mut ws = spawn_ws(WsConfig::new(url), Secret::new(token.clone()));
    let stores = Stores::new();
    let ready = match wait_ready(&mut ws).await {
        Ok(r) => r,
        Err(e) => {
            ws.cancel.cancel(); // sinon la tâche WS retenterait indéfiniment
            return Err(e);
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

    let http = HttpClient::new(origin.as_str(), USER_AGENT)?.with_token(Secret::new(token.clone()));
    // Le `ready` ne contient pas les amis : utiles pour démarrer un DM. Au mieux.
    match http.list_friends().await {
        Ok(f) => {
            stores.social.replace_friends(&f);
        }
        Err(e) => tracing::warn!(error = %e, "liste d'amis indisponible"),
    }
    // Réglages de notification (niveau, sourdine) : sans eux, tout canal est au niveau par défaut.
    match http.list_notification_settings().await {
        Ok(all) => stores.notifications.replace(&all),
        Err(e) => tracing::warn!(error = %e, "réglages de notification indisponibles"),
    }
    let cancel = ws.cancel;
    Ok(Session {
        auth: Auth {
            token: Secret::new(token),
            user: ready.user.clone(),
            instance: origin,
        },
        stores,
        backend: Arc::new(TransportBackend::new(http, ws.outbound)),
        shutdown: Arc::new(move || cancel.cancel()),
    })
}

const USER_AGENT: &str = "backspace-client/0.0.1";

/// Adaptateur `Connector` (port de `core`) : authentification REST puis `establish`.
pub struct TransportConnector;

impl TransportConnector {
    async fn open(c: Credentials, register: bool) -> Result<Session, String> {
        let origin = crate::config::Config::from_instance(&c.instance)
            .map_err(|e| format!("{e:#}"))?
            .origin;
        let http = HttpClient::new(origin.as_str(), USER_AGENT).map_err(|e| e.to_string())?;
        let auth = if register {
            http.register(&RegisterRequest {
                username: c.username,
                password: c.password,
                invite_token: c.invite,
                ..Default::default()
            })
            .await
        } else {
            http.login(&LoginRequest {
                username: c.username,
                password: c.password,
            })
            .await
        }
        .map_err(|e| crate::i18n::describe(&e))?;
        establish(origin, auth.token.expose().clone())
            .await
            .map_err(|e| format!("{e:#}"))
    }
}

impl Connector for TransportConnector {
    fn login(&self, creds: Credentials) -> BoxFut<Result<Session, String>> {
        Box::pin(Self::open(creds, false))
    }
    fn register(&self, creds: Credentials) -> BoxFut<Result<Session, String>> {
        Box::pin(Self::open(creds, true))
    }
}

/// Point d'entrée synchrone : ouvre la fenêtre sur l'écran de connexion (Iced crée son propre
/// runtime pour les tâches ; on est hors `block_on`). Le jeton n'est jamais écrit sur disque ni
/// dans le trousseau : la session disparaît avec la fenêtre.
pub fn run_chat(rt: &tokio::runtime::Runtime, instance: &str) -> Result<()> {
    let _enter = rt.enter();
    let app = bs_ui::app::App::signed_out(Arc::new(TransportConnector), instance);
    bs_ui::app::run(app).map_err(|e| anyhow::anyhow!("Erreur UI : {e}"))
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

    fn dm_wire(id: &str, dm: &str) -> serde_json::Value {
        serde_json::json!({"id":id,"dmChannelId":dm,"userId":"7","content":"c","createdAt":1})
    }

    #[tokio::test]
    async fn backend_dm_methods_use_the_dm_endpoints_and_convert() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/dm/30/messages"))
            .respond_with(ResponseTemplate::new(201).set_body_json(dm_wire("8", "30")))
            .mount(&s)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/dm/30/messages"))
            .and(query_param("before", "50"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!([
                dm_wire("5", "30"),
                dm_wire("pas-un-id", "30"),
                dm_wire("6", "30")
            ])))
            .mount(&s)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/dm"))
            .respond_with(ResponseTemplate::new(201).set_body_json(serde_json::json!({
                "id":"70","createdAt":1,
                "members":[{"id":"8","username":"alice","status":"online"}]
            })))
            .mount(&s)
            .await;
        let (tx, _rx) = mpsc::channel(4);
        let b = TransportBackend::new(HttpClient::new(&s.uri(), "t").unwrap(), tx);
        let sent = b.send_dm_message(sf(30), "c".into()).await.unwrap();
        assert_eq!((sent.id, sent.channel_id), (sf(8), sf(30)));
        let page = b.load_dm_messages(sf(30), Some(sf(50))).await.unwrap();
        assert_eq!(
            page.iter().map(|m| m.id.as_u64()).collect::<Vec<_>>(),
            [5, 6]
        );
        let dm = b.open_dm(sf(8)).await.unwrap();
        assert_eq!((dm.id, dm.title(Some(sf(7))).as_str()), (sf(70), "alice"));
        let body = &s.received_requests().await.unwrap();
        let open = body.iter().find(|r| r.url.path() == "/api/dm").unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&open.body).unwrap(),
            serde_json::json!({"userId":"8"})
        );
    }

    fn creds(instance: &str) -> Credentials {
        Credentials {
            instance: instance.into(),
            username: "alice".into(),
            password: Secret::new("motdepasse-secret".into()),
            invite: Some("inv".into()),
        }
    }

    #[tokio::test]
    async fn connector_rejects_a_bad_instance_without_any_request() {
        let e = TransportConnector
            .login(creds("pas une url"))
            .await
            .err()
            .unwrap();
        assert!(!e.is_empty() && !e.contains("motdepasse-secret"), "{e}");
    }

    #[tokio::test]
    async fn connector_reports_a_refused_login_readably_and_sends_the_credentials_once() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/auth/login"))
            .respond_with(
                ResponseTemplate::new(401)
                    .set_body_json(serde_json::json!({"error":"Invalid credentials"})),
            )
            .expect(1)
            .mount(&s)
            .await;
        let e = TransportConnector
            .login(creds(&s.uri()))
            .await
            .err()
            .unwrap();
        assert!(!e.is_empty() && !e.contains("motdepasse-secret"), "{e}");
        let reqs = s.received_requests().await.unwrap();
        assert_eq!(reqs.len(), 1);
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&reqs[0].body).unwrap(),
            serde_json::json!({"username":"alice","password":"motdepasse-secret"}),
            "la connexion n'envoie pas l'invitation"
        );
    }

    #[tokio::test]
    async fn connector_register_sends_the_invite_token() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/auth/register"))
            .respond_with(
                ResponseTemplate::new(403)
                    .set_body_json(serde_json::json!({"error":"Registration closed"})),
            )
            .mount(&s)
            .await;
        assert!(TransportConnector.register(creds(&s.uri())).await.is_err());
        let reqs = s.received_requests().await.unwrap();
        let body: serde_json::Value = serde_json::from_slice(&reqs[0].body).unwrap();
        assert_eq!(body["inviteToken"], "inv");
        assert_eq!(body["username"], "alice");
    }

    #[tokio::test]
    async fn set_status_patches_me_and_voice_events_use_the_ws_wire_format() {
        let s = MockServer::start().await;
        Mock::given(method("PATCH"))
            .and(path("/api/users/@me"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "id":"7","username":"moi","status":"dnd"
            })))
            .expect(1)
            .mount(&s)
            .await;
        let (tx, mut rx) = mpsc::channel(4);
        let b = TransportBackend::new(HttpClient::new(&s.uri(), "t").unwrap(), tx);
        b.set_status(ChosenStatus::Dnd).await.unwrap();
        let req = &s.received_requests().await.unwrap()[0];
        assert_eq!(&req.body[..], br#"{"status":"dnd"}"#);

        b.send_event(bs_core::leave_event()).unwrap();
        b.send_event(bs_core::status_event(bs_protocol::VoiceFlags {
            is_muted: true,
            ..Default::default()
        }))
        .unwrap();
        let wire = |ev| serde_json::to_string(&ev).unwrap();
        assert_eq!(wire(rx.recv().await.unwrap()), r#"{"type":"voice_leave"}"#);
        let st = wire(rx.recv().await.unwrap());
        assert!(
            st.contains(r#""type":"voice_status""#) && st.contains(r#""isMuted":true"#),
            "{st}"
        );
        assert!(!b.media_available());
    }

    #[tokio::test]
    async fn send_event_reports_a_closed_connection() {
        let (tx, rx) = mpsc::channel(1);
        drop(rx);
        let b = TransportBackend::new(HttpClient::new("http://127.0.0.1:1", "t").unwrap(), tx);
        assert!(b.send_event(bs_core::leave_event()).is_err());
    }

    fn space_json(id: &str, with_channels: bool) -> serde_json::Value {
        let ch = if with_channels {
            serde_json::json!([{"id":"50","spaceId":id,"name":"general","type":"text","position":0}])
        } else {
            serde_json::json!([])
        };
        serde_json::json!({"id":id,"name":"s","ownerId":"9","channels":ch})
    }

    #[tokio::test]
    async fn join_by_code_rereads_the_space_to_get_its_channels() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/spaces/join"))
            .respond_with(ResponseTemplate::new(200).set_body_json(space_json("5", false)))
            .mount(&s)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/spaces/5"))
            .respond_with(ResponseTemplate::new(200).set_body_json(space_json("5", true)))
            .mount(&s)
            .await;
        let (tx, _rx) = mpsc::channel(4);
        let b = TransportBackend::new(HttpClient::new(&s.uri(), "t").unwrap(), tx);
        let w = b.join_by_code("abc".into()).await.unwrap();
        assert_eq!(w.channels.len(), 1);
        let reqs = s.received_requests().await.unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&reqs[0].body).unwrap(),
            serde_json::json!({"inviteCode":"abc"})
        );
    }

    #[tokio::test]
    async fn invite_public_join_explore_and_group_use_the_server_routes() {
        let s = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/api/spaces/5/invite"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(serde_json::json!({"inviteCode":"zz"})),
            )
            .mount(&s)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/spaces/6/public-join"))
            .respond_with(ResponseTemplate::new(200).set_body_json(space_json("6", true)))
            .mount(&s)
            .await;
        Mock::given(method("GET"))
            .and(path("/api/spaces/explore"))
            .and(query_param("q", "ru"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "spaces":[
                    {"id":"6","name":"rust","visibility":"public","memberCount":4,"createdAt":1,"joined":false},
                    {"id":"bad","name":"x","visibility":"public","memberCount":1,"createdAt":1,"joined":false}
                ],"total":2,"totalAll":2,"discoveryEnabled":true
            })))
            .mount(&s)
            .await;
        Mock::given(method("POST"))
            .and(path("/api/dm/group"))
            .respond_with(ResponseTemplate::new(201).set_body_json(serde_json::json!({
                "id":"80","ownerId":"1","createdAt":1,"members":[]
            })))
            .mount(&s)
            .await;
        let (tx, _rx) = mpsc::channel(4);
        let b = TransportBackend::new(HttpClient::new(&s.uri(), "t").unwrap(), tx);
        assert_eq!(b.create_invite(sf(5)).await.unwrap(), "zz");
        assert_eq!(b.public_join(sf(6)).await.unwrap().id, "6");
        let found = b.explore("ru".into()).await.unwrap();
        assert_eq!(found.len(), 1, "entrée à identifiant invalide ignorée");
        assert_eq!(
            (found[0].id, found[0].members, found[0].joined),
            (sf(6), 4, false)
        );
        let g = b.create_group_dm(vec![sf(2), sf(3)]).await.unwrap();
        assert!(g.is_group);
        let reqs = s.received_requests().await.unwrap();
        let body = reqs
            .iter()
            .find(|r| r.url.path() == "/api/dm/group")
            .unwrap();
        assert_eq!(
            serde_json::from_slice::<serde_json::Value>(&body.body).unwrap(),
            serde_json::json!({"users":[{"id":"2"},{"id":"3"}]})
        );
    }
}
