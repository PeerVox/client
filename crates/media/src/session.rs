use crate::{
    client::{BoxFut, LiveKitClient, RoomConnector},
    error::LiveKitError,
    room::{DmCallRoom, VoiceRoom},
};
use bs_protocol::{LiveKitTarget, LiveKitTokenResponse, Snowflake};
use bs_transport::{HttpClient, TransportError};

/// Fournisseur de jeton (le serveur émet le jeton ; voir `HttpClient::livekit_token`).
pub trait TokenSource: Send + Sync {
    fn token(&self, target: LiveKitTarget) -> BoxFut<Result<LiveKitTokenResponse, TransportError>>;
}
impl TokenSource for HttpClient {
    fn token(&self, target: LiveKitTarget) -> BoxFut<Result<LiveKitTokenResponse, TransportError>> {
        let c = self.clone();
        Box::pin(async move { c.livekit_token(&target).await })
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ActiveRoom {
    Voice(VoiceRoom),
    DmCall(DmCallRoom),
}

/// Une seule room active à la fois (le serveur impose une room vocale par utilisateur) :
/// rejoindre une room quitte la précédente.
/// Hors périmètre 3.1 : événements WS `voice_join`/`voice_leave`, états, modération, appareils.
pub struct VoiceSession<T: TokenSource, C: RoomConnector, F: Fn() -> C> {
    tokens: T,
    make_connector: F,
    current: Option<(ActiveRoom, LiveKitClient<C>)>,
}
impl<T: TokenSource, C: RoomConnector, F: Fn() -> C> VoiceSession<T, C, F> {
    pub fn new(tokens: T, make_connector: F) -> Self {
        Self {
            tokens,
            make_connector,
            current: None,
        }
    }
    pub fn active(&self) -> Option<&ActiveRoom> {
        self.current.as_ref().map(|(r, _)| r)
    }
    pub async fn join_voice_channel(
        &mut self,
        channel_id: Snowflake,
    ) -> Result<VoiceRoom, LiveKitError> {
        let room = VoiceRoom::new(channel_id);
        self.join(ActiveRoom::Voice(room.clone()), room.target())
            .await?;
        Ok(room)
    }
    pub async fn leave_voice_channel(&mut self) -> Result<(), LiveKitError> {
        self.leave(|r| matches!(r, ActiveRoom::Voice(_))).await
    }
    /// `federated_id` : celui du DM s'il existe (nom de room stable entre instances).
    pub async fn join_dm_call(
        &mut self,
        dm_id: Snowflake,
        federated_id: Option<&str>,
    ) -> Result<DmCallRoom, LiveKitError> {
        let room = DmCallRoom::new(dm_id, federated_id);
        self.join(ActiveRoom::DmCall(room.clone()), room.target())
            .await?;
        Ok(room)
    }
    pub async fn leave_dm_call(&mut self) -> Result<(), LiveKitError> {
        self.leave(|r| matches!(r, ActiveRoom::DmCall(_))).await
    }
    async fn join(&mut self, room: ActiveRoom, target: LiveKitTarget) -> Result<(), LiveKitError> {
        if let Some((_, mut old)) = self.current.take() {
            let _ = old.disconnect().await; // meilleure tentative : on bascule de toute façon
        }
        let t = self.tokens.token(target).await?;
        let mut client = LiveKitClient::new(t.url, t.token, (self.make_connector)());
        client.connect().await?;
        self.current = Some((room, client));
        Ok(())
    }
    async fn leave(&mut self, kind: impl Fn(&ActiveRoom) -> bool) -> Result<(), LiveKitError> {
        match self.current.take() {
            Some((r, mut c)) if kind(&r) => c.disconnect().await,
            other => {
                self.current = other;
                Err(LiveKitError::NotConnected)
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::{Arc, Mutex};

    type Log = Arc<Mutex<Vec<String>>>;
    struct Fake(Log, bool);
    impl RoomConnector for Fake {
        fn connect(&mut self, url: &str, token: &str) -> BoxFut<Result<(), LiveKitError>> {
            self.0
                .lock()
                .unwrap()
                .push(format!("connect {url} {token}"));
            let ok = self.1;
            Box::pin(async move {
                if ok {
                    Ok(())
                } else {
                    Err(LiveKitError::Connect("refusé".into()))
                }
            })
        }
        fn disconnect(&mut self) -> BoxFut<Result<(), LiveKitError>> {
            self.0.lock().unwrap().push("disconnect".into());
            Box::pin(async { Ok(()) })
        }
    }
    struct Tokens(Log, Option<u16>);
    impl TokenSource for Tokens {
        fn token(&self, t: LiveKitTarget) -> BoxFut<Result<LiveKitTokenResponse, TransportError>> {
            self.0
                .lock()
                .unwrap()
                .push(format!("token {}", serde_json::to_string(&t).unwrap()));
            let fail = self.1;
            Box::pin(async move {
                match fail {
                    Some(status) => Err(TransportError::Api {
                        status,
                        code: None,
                        message: "x".into(),
                        details: None,
                    }),
                    None => Ok(serde_json::from_str(r#"{"token":"tk","url":"wss://lk"}"#).unwrap()),
                }
            })
        }
    }
    fn sid(n: &str) -> Snowflake {
        Snowflake::parse(n).unwrap()
    }
    fn session(
        fail_token: Option<u16>,
        connect_ok: bool,
    ) -> (Log, VoiceSession<Tokens, Fake, impl Fn() -> Fake>) {
        let log: Log = Default::default();
        let l = log.clone();
        let s = VoiceSession::new(Tokens(log.clone(), fail_token), move || {
            Fake(l.clone(), connect_ok)
        });
        (log, s)
    }

    #[tokio::test]
    async fn client_connect_disconnect_lifecycle() {
        let log: Log = Default::default();
        let mut c = LiveKitClient::new("wss://lk", "tk", Fake(log.clone(), true));
        assert!(matches!(
            c.disconnect().await,
            Err(LiveKitError::NotConnected)
        ));
        c.connect().await.unwrap();
        assert!(c.is_connected());
        assert!(matches!(
            c.connect().await,
            Err(LiveKitError::AlreadyConnected)
        ));
        c.disconnect().await.unwrap();
        assert!(!c.is_connected());
        assert_eq!(*log.lock().unwrap(), ["connect wss://lk tk", "disconnect"]);
    }
    #[tokio::test]
    async fn client_rejects_empty_credentials() {
        let log: Log = Default::default();
        for (u, t) in [("", "tk"), ("wss://lk", "")] {
            let mut c = LiveKitClient::new(u, t, Fake(log.clone(), true));
            assert!(matches!(
                c.connect().await,
                Err(LiveKitError::InvalidCredentials)
            ));
        }
        assert!(log.lock().unwrap().is_empty());
    }
    #[tokio::test]
    async fn failed_connect_leaves_client_disconnected() {
        let log: Log = Default::default();
        let mut c = LiveKitClient::new("wss://lk", "tk", Fake(log, false));
        assert!(matches!(c.connect().await, Err(LiveKitError::Connect(_))));
        assert!(!c.is_connected());
    }
    #[tokio::test]
    async fn join_and_leave_voice_channel() {
        let (log, mut s) = session(None, true);
        let room = s.join_voice_channel(sid("5")).await.unwrap();
        assert_eq!(room.room_name, "5");
        assert_eq!(s.active(), Some(&ActiveRoom::Voice(room)));
        s.leave_voice_channel().await.unwrap();
        assert_eq!(s.active(), None);
        assert_eq!(
            *log.lock().unwrap(),
            [
                r#"token {"channelId":"5"}"#,
                "connect wss://lk tk",
                "disconnect"
            ]
        );
    }
    #[tokio::test]
    async fn join_and_leave_dm_call() {
        let (log, mut s) = session(None, true);
        let room = s.join_dm_call(sid("6"), None).await.unwrap();
        assert_eq!(room.room_name, "dm-6");
        s.leave_dm_call().await.unwrap();
        assert_eq!(log.lock().unwrap()[0], r#"token {"dmChannelId":"6"}"#);
    }
    #[tokio::test]
    async fn joining_another_room_leaves_the_previous_one() {
        let (log, mut s) = session(None, true);
        s.join_voice_channel(sid("5")).await.unwrap();
        s.join_dm_call(sid("6"), Some("fed")).await.unwrap();
        assert!(matches!(s.active(), Some(ActiveRoom::DmCall(r)) if r.room_name == "fed"));
        let l = log.lock().unwrap();
        assert_eq!(l.iter().filter(|e| *e == "disconnect").count(), 1);
        assert!(
            l.iter().position(|e| e == "disconnect")
                < l.iter().position(|e| e.contains("dmChannelId"))
        );
    }
    #[tokio::test]
    async fn leave_wrong_kind_or_idle_is_an_error_and_keeps_room() {
        let (_, mut s) = session(None, true);
        assert!(matches!(
            s.leave_voice_channel().await,
            Err(LiveKitError::NotConnected)
        ));
        s.join_voice_channel(sid("5")).await.unwrap();
        assert!(matches!(
            s.leave_dm_call().await,
            Err(LiveKitError::NotConnected)
        ));
        assert!(s.active().is_some());
    }
    #[tokio::test]
    async fn token_refusal_does_not_connect() {
        let (log, mut s) = session(Some(403), true);
        assert!(matches!(
            s.join_voice_channel(sid("5")).await,
            Err(LiveKitError::Token(TransportError::Api { status: 403, .. }))
        ));
        assert_eq!(s.active(), None);
        assert_eq!(log.lock().unwrap().len(), 1);
    }
    #[tokio::test]
    async fn connect_failure_leaves_no_active_room() {
        let (_, mut s) = session(None, false);
        assert!(matches!(
            s.join_voice_channel(sid("5")).await,
            Err(LiveKitError::Connect(_))
        ));
        assert_eq!(s.active(), None);
    }
}
