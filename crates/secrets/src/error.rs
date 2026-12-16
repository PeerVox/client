#[derive(Debug, thiserror::Error)]
pub enum SecretsError {
    #[error("keyring indisponible : {0}")]
    Unavailable(String),
    #[error("erreur keyring : {0}")]
    Backend(String),
}
