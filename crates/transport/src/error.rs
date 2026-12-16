use bs_protocol::ErrorCode;
use serde_json::Value;
use std::collections::BTreeMap;
#[derive(Debug, thiserror::Error)]
pub enum TransportError {
    #[error("réseau : {0}")]
    Network(String),
    #[error("réponse invalide : {0}")]
    Decode(String),
    #[error("API {status} {code:?} : {message}")]
    Api {
        status: u16,
        code: Option<ErrorCode>,
        message: String,
        details: Option<BTreeMap<String, Value>>,
    },
    #[error("limite de débit, réessayer dans {retry_after}s")]
    RateLimited { retry_after: u64 },
    #[error("authentification WS refusée : {0}")]
    AuthRejected(String),
    #[error("délai dépassé")]
    Timeout,
    #[error("connexion fermée")]
    Closed,
}
