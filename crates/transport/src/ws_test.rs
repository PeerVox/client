//! Tests du superviseur WebSocket
//!
//! Ces tests vérifient la logique de classification des erreurs d'auth
//! et la structure de base du superviseur WS.
//!
//! Note : Les tests d'intégration complets (handshake auth→ready, heartbeat,
//! reconnexion) nécessitent un serveur WS local et seront ajoutés dans M1.

use crate::ws::{classify_auth_error, CloseReason, ConnState, WsConfig};
use std::time::Duration;

#[test]
fn classify_auth_error_recognizes_invalid_token() {
    assert!(classify_auth_error("Invalid token"));
}

#[test]
fn classify_auth_error_recognizes_revoked_token() {
    assert!(classify_auth_error("Token has been revoked"));
}

#[test]
fn classify_auth_error_recognizes_deleted_account() {
    assert!(classify_auth_error("This account has been deleted"));
}

#[test]
fn classify_auth_error_rejects_other_messages() {
    assert!(!classify_auth_error("Some other error"));
    assert!(!classify_auth_error(""));
    assert!(!classify_auth_error("Invalid credentials"));
}

#[test]
fn ws_config_new_has_correct_defaults() {
    let url = url::Url::parse("ws://localhost:8080/ws").unwrap();
    let cfg = WsConfig::new(url);

    // Vérifier que les valeurs par défaut sont correctes
    // Note : ClientKind n'implémente pas PartialEq, donc on ne peut pas comparer directement
    assert_eq!(cfg.auth_timeout, Duration::from_secs(10));
    assert_eq!(cfg.heartbeat_interval, Duration::from_secs(15));
    assert_eq!(cfg.dead_after, Duration::from_secs(45));
}

#[test]
fn conn_state_variants_are_distinct() {
    let s1 = ConnState::Connecting;
    let s2 = ConnState::Authenticating;
    let s3 = ConnState::Ready;
    let s4 = ConnState::Reconnecting { attempt: 1 };
    let s5 = ConnState::Closed(CloseReason::Cancelled);
    let s6 = ConnState::Closed(CloseReason::AuthFailed("test".into()));

    assert_ne!(s1, s2);
    assert_ne!(s2, s3);
    assert_ne!(s3, s4);
    assert_ne!(s4, s5);
    assert_ne!(s5, s6);
}

#[test]
fn close_reason_auth_failed_contains_message() {
    let reason = CloseReason::AuthFailed("Invalid token".into());
    match reason {
        CloseReason::AuthFailed(msg) => assert_eq!(msg, "Invalid token"),
        _ => panic!("Expected AuthFailed variant"),
    }
}

// TODO M1 : Tests d'intégration complets
// - Handshake auth→ready avec serveur local
// - Heartbeat ping/pong
// - Reconnexion exponentielle
// - Non-reconnexion sur Invalid token
// - Timeout auth (10s)
// - Dead after (45s sans activité)

/// Serveur WS local : auth → ready → `message_created`, puis attend un `channel_ack`.
#[tokio::test]
async fn ws_delivers_events_and_sends_outbound_ack() {
    use crate::ws::{spawn_ws, WsMessage};
    use bs_protocol::{ClientEvent, Secret};
    use futures_util::{SinkExt, StreamExt};
    use tokio::net::TcpListener;
    use tokio_tungstenite::{accept_async, tungstenite::Message};

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let server = tokio::spawn(async move {
        let (sock, _) = listener.accept().await.unwrap();
        let mut ws = accept_async(sock).await.unwrap();
        let first = ws.next().await.unwrap().unwrap().into_text().unwrap();
        let v: serde_json::Value = serde_json::from_str(&first).unwrap();
        assert_eq!(
            (v["type"].as_str(), v["token"].as_str()),
            (Some("auth"), Some("tok"))
        );
        ws.send(Message::Text(
            r#"{"type":"ready","user":{"id":"7","username":"u","status":"online"},"spaces":[],"dmChannels":[]}"#.into(),
        ))
        .await
        .unwrap();
        ws.send(Message::Text(
            r#"{"type":"message_created","message":{"id":"5","channelId":"10","userId":"7","content":"hi"}}"#.into(),
        ))
        .await
        .unwrap();
        // ignore les ping applicatifs éventuels
        loop {
            let t = ws.next().await.unwrap().unwrap().into_text().unwrap();
            let v: serde_json::Value = serde_json::from_str(&t).unwrap();
            if v["type"] == "channel_ack" {
                return v;
            }
        }
    });

    let url = url::Url::parse(&format!("ws://127.0.0.1:{port}/ws")).unwrap();
    let mut h = spawn_ws(WsConfig::new(url), Secret::new("tok".into()));
    let wait = Duration::from_secs(5);
    assert!(matches!(
        tokio::time::timeout(wait, h.events.recv()).await.unwrap(),
        Some(WsMessage::Ready(_))
    ));
    match tokio::time::timeout(wait, h.events.recv()).await.unwrap() {
        Some(WsMessage::Event(v)) => assert_eq!(v["type"], "message_created"),
        _ => panic!("événement attendu"),
    }
    h.outbound
        .send(ClientEvent::ChannelAck {
            channel_id: "10".into(),
            message_id: "5".into(),
        })
        .await
        .unwrap();
    let ack = tokio::time::timeout(wait, server).await.unwrap().unwrap();
    assert_eq!(
        (ack["channelId"].as_str(), ack["messageId"].as_str()),
        (Some("10"), Some("5"))
    );
    h.cancel.cancel();
}

#[test]
fn reconnect_delay_restarts_after_a_stable_connection() {
    use crate::ws::next_attempt;
    assert_eq!(next_attempt(0, false), 1);
    assert_eq!(next_attempt(7, false), 8);
    assert_eq!(next_attempt(7, true), 1);
}

/// Le serveur accepte la connexion TCP mais ne répond jamais : le client doit
/// abandonner et réessayer au lieu de rester bloqué.
#[tokio::test]
async fn ws_gives_up_on_a_silent_handshake() {
    use crate::ws::spawn_ws;
    use bs_protocol::Secret;

    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let port = listener.local_addr().unwrap().port();
    let url = url::Url::parse(&format!("ws://127.0.0.1:{port}/ws")).unwrap();
    let mut config = WsConfig::new(url);
    config.auth_timeout = Duration::from_millis(200);
    let mut handle = spawn_ws(config, Secret::new("tok".into()));

    let retried = tokio::time::timeout(
        Duration::from_secs(5),
        handle
            .state
            .wait_for(|state| matches!(state, ConnState::Reconnecting { .. })),
    )
    .await;
    assert!(retried.is_ok(), "aucune nouvelle tentative");
    handle.cancel.cancel();
    drop(listener);
}
