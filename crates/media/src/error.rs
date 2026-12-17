use bs_transport::TransportError;
#[derive(Debug, thiserror::Error)]
pub enum LiveKitError {
    #[error("URL ou jeton LiveKit vide")]
    InvalidCredentials,
    #[error("déjà connecté")]
    AlreadyConnected,
    #[error("non connecté")]
    NotConnected,
    #[error("connexion LiveKit : {0}")]
    Connect(String),
    #[error("déconnexion LiveKit : {0}")]
    Disconnect(String),
    #[error("jeton : {0}")]
    Token(#[from] TransportError),
}
