//! Tests du superviseur WebSocket
//!
//! Ces tests vérifient la logique de classification des erreurs d'auth
//! et la structure de base du superviseur WS.
//!
//! Note : Les tests d'intégration complets (handshake auth→ready, heartbeat,
//! reconnexion) nécessitent un serveur WS local et seront ajoutés dans M1.

use super::*;
use bs_protocol::ClientKind;
use std::time::Duration;
use crate::ws::{classify_auth_error, CloseReason, ConnState, WsConfig};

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