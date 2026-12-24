use crate::backoff::next_delay;
use bs_protocol::{ClientEvent, ClientKind, Ready, Secret, ServerEvent};
use futures_util::{SinkExt, StreamExt};
use serde_json::Value;
use std::time::Duration;
use tokio::{
    sync::{mpsc, watch},
    task::JoinHandle,
    time::{interval, timeout, Instant, MissedTickBehavior},
};
use tokio_tungstenite::{
    connect_async,
    tungstenite::{protocol::frame::coding::CloseCode, Message},
};
use tokio_util::sync::CancellationToken;

/// Une connexion restée « prête » aussi longtemps remet le délai de reconnexion à zéro.
const STABLE_AFTER: Duration = Duration::from_secs(30);

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ConnState {
    Connecting,
    Authenticating,
    Ready,
    Reconnecting { attempt: u32 },
    Closed(CloseReason),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CloseReason {
    Cancelled,
    AuthFailed(String),
}

#[derive(Clone, Debug)]
pub struct WsConfig {
    pub url: url::Url,
    pub client_kind: ClientKind,
    pub auth_timeout: Duration,
    pub heartbeat_interval: Duration,
    pub dead_after: Duration,
}

impl WsConfig {
    pub fn new(url: url::Url) -> Self {
        Self {
            url,
            client_kind: ClientKind::Desktop,
            auth_timeout: Duration::from_secs(10),
            heartbeat_interval: Duration::from_secs(15),
            dead_after: Duration::from_secs(45),
        }
    }
}

pub enum WsMessage {
    Ready(Box<Ready>),
    Event(Value),
}

pub struct WsHandle {
    /// Événements client à envoyer (ex. `channel_ack`) ; perdus si la connexion est coupée.
    pub outbound: mpsc::Sender<ClientEvent>,
    pub state: watch::Receiver<ConnState>,
    pub events: mpsc::Receiver<WsMessage>,
    pub cancel: CancellationToken,
    pub join: JoinHandle<()>,
}

pub fn classify_auth_error(message: &str) -> bool {
    matches!(
        message,
        "Invalid token" | "Token has been revoked" | "This account has been deleted"
    )
}

pub fn spawn_ws(cfg: WsConfig, token: Secret<String>) -> WsHandle {
    let (tx_state, state) = watch::channel(ConnState::Connecting);
    let (tx_events, events) = mpsc::channel(256);
    let (outbound, rx_out) = mpsc::channel(64);
    let cancel = CancellationToken::new();
    let c = cancel.clone();
    let join =
        tokio::spawn(async move { supervise(cfg, token, tx_state, tx_events, rx_out, c).await });
    WsHandle {
        outbound,
        state,
        events,
        cancel,
        join,
    }
}

async fn supervise(
    cfg: WsConfig,
    token: Secret<String>,
    state: watch::Sender<ConnState>,
    events: mpsc::Sender<WsMessage>,
    mut outbound: mpsc::Receiver<ClientEvent>,
    cancel: CancellationToken,
) {
    let mut attempt = 0u32;
    loop {
        if cancel.is_cancelled() {
            let _ = state.send(ConnState::Closed(CloseReason::Cancelled));
            return;
        }
        let _ = state.send(if attempt == 0 {
            ConnState::Connecting
        } else {
            ConnState::Reconnecting { attempt }
        });
        let started = Instant::now();
        let result = run_connection(&cfg, &token, &state, &events, &mut outbound, &cancel).await;
        if let Some(reason) = result {
            let _ = state.send(ConnState::Closed(CloseReason::AuthFailed(reason)));
            return;
        }
        let stable = *state.borrow() == ConnState::Ready && started.elapsed() >= STABLE_AFTER;
        attempt = next_attempt(attempt, stable);
        let delay = next_delay(attempt - 1);
        tokio::select! {
            _ = cancel.cancelled() => {
                let _ = state.send(ConnState::Closed(CloseReason::Cancelled));
                return;
            }
            _ = tokio::time::sleep(delay) => {}
        }
    }
}

/// Sans remise à zéro, quelques coupures dans la journée suffisent pour que
/// chaque reconnexion attende ensuite le délai maximal.
pub(crate) fn next_attempt(previous: u32, was_stable: bool) -> u32 {
    if was_stable {
        1
    } else {
        previous.saturating_add(1)
    }
}

/// `false` si l'envoi échoue ou reste bloqué : un réseau figé ne doit pas
/// suspendre la boucle qui surveille la connexion.
async fn send<S>(ws: &mut S, message: Message, limit: Duration) -> bool
where
    S: futures_util::Sink<Message> + Unpin,
{
    matches!(timeout(limit, ws.send(message)).await, Ok(Ok(())))
}

async fn run_connection(
    cfg: &WsConfig,
    token: &Secret<String>,
    state: &watch::Sender<ConnState>,
    events: &mpsc::Sender<WsMessage>,
    outbound: &mut mpsc::Receiver<ClientEvent>,
    cancel: &CancellationToken,
) -> Option<String> {
    let (mut ws, _) = tokio::select! {
        _ = cancel.cancelled() => return None,
        r = timeout(cfg.auth_timeout, connect_async(cfg.url.as_str())) => match r {
            Ok(Ok(v)) => v,
            _ => return None,
        }
    };
    let _ = state.send(ConnState::Authenticating);
    let auth = ClientEvent::Auth {
        token: Secret::new(token.expose().clone()),
        client: Some(cfg.client_kind),
    };
    let text = serde_json::to_string(&auth).ok()?;
    if !send(&mut ws, Message::Text(text.into()), cfg.auth_timeout).await {
        return None;
    }
    let first = tokio::select! {
        _ = cancel.cancelled() => return None,
        r = timeout(cfg.auth_timeout, ws.next()) => match r {
            Ok(Some(Ok(m))) => m,
            _ => return None,
        }
    };
    let first_text = match first {
        Message::Text(s) => s.to_string(),
        Message::Close(Some(frame)) if frame.code == CloseCode::Library(4001) => {
            return Some("close code 4001".into());
        }
        _ => return None,
    };
    let event = serde_json::from_str::<ServerEvent>(&first_text).ok()?;
    match event {
        ServerEvent::Ready(ready) => {
            let _ = state.send(ConnState::Ready);
            if events.send(WsMessage::Ready(ready)).await.is_err() {
                return None;
            }
        }
        ServerEvent::Error(e) if classify_auth_error(&e.message) => {
            return Some(e.message);
        }
        _ => return None,
    }

    let started = Instant::now();
    let mut last_seen = Instant::now();
    let mut tick = interval(cfg.heartbeat_interval);
    tick.set_missed_tick_behavior(MissedTickBehavior::Delay);
    tick.tick().await;

    loop {
        tokio::select! {
            _ = cancel.cancelled() => return None,
            Some(ev) = outbound.recv() => {
                if let Ok(text) = serde_json::to_string(&ev) {
                    if !send(&mut ws, Message::Text(text.into()), cfg.auth_timeout).await {
                        return None;
                    }
                }
            }
            _ = tick.tick() => {
                if last_seen.elapsed() >= cfg.dead_after {
                    return None;
                }
                let ping = serde_json::to_string(&ClientEvent::Ping)
                    .unwrap_or_else(|_| "{\"type\":\"ping\"}".into());
                if !send(&mut ws, Message::Text(ping.into()), cfg.auth_timeout).await {
                    return None;
                }
            }
            incoming = ws.next() => match incoming {
                Some(Ok(Message::Text(t))) => {
                    last_seen = Instant::now();
                    if let Ok(ServerEvent::Pong) = serde_json::from_str::<ServerEvent>(&t) {
                        continue;
                    }
                    if let Ok(ServerEvent::Ready(r)) = serde_json::from_str::<ServerEvent>(&t) {
                        if events.send(WsMessage::Ready(r)).await.is_err() {
                            return None;
                        }
                        if started.elapsed() >= Duration::from_secs(30) {
                            let _ = state.send(ConnState::Ready);
                        }
                    } else if let Ok(v) = serde_json::from_str::<Value>(&t) {
                        let _ = events.send(WsMessage::Event(v)).await;
                    }
                }
                Some(Ok(Message::Ping(v))) => {
                    last_seen = Instant::now();
                    if !send(&mut ws, Message::Pong(v), cfg.auth_timeout).await {
                        return None;
                    }
                }
                Some(Ok(_)) => {
                    last_seen = Instant::now();
                }
                _ => return None,
            }
        }
    }
}
