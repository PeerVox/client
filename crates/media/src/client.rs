use crate::error::LiveKitError;
use bs_protocol::Secret;
use std::{future::Future, pin::Pin};

pub type BoxFut<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// Connexion transport à une room (SDK LiveKit réel ou double de test).
pub trait RoomConnector: Send + 'static {
    fn connect(&mut self, url: &str, token: &str) -> BoxFut<Result<(), LiveKitError>>;
    fn disconnect(&mut self) -> BoxFut<Result<(), LiveKitError>>;
}

/// Client LiveKit pour une URL et un jeton donnés.
pub struct LiveKitClient<C: RoomConnector> {
    url: String,
    token: Secret<String>,
    connector: C,
    connected: bool,
}
impl<C: RoomConnector> LiveKitClient<C> {
    pub fn new(url: impl Into<String>, token: impl Into<String>, connector: C) -> Self {
        Self {
            url: url.into(),
            token: Secret::new(token.into()),
            connector,
            connected: false,
        }
    }
    pub fn is_connected(&self) -> bool {
        self.connected
    }
    pub async fn connect(&mut self) -> Result<(), LiveKitError> {
        if self.url.is_empty() || self.token.expose().is_empty() {
            return Err(LiveKitError::InvalidCredentials);
        }
        if self.connected {
            return Err(LiveKitError::AlreadyConnected);
        }
        self.connector
            .connect(&self.url, self.token.expose())
            .await?;
        self.connected = true;
        Ok(())
    }
    pub async fn disconnect(&mut self) -> Result<(), LiveKitError> {
        if !self.connected {
            return Err(LiveKitError::NotConnected);
        }
        self.connected = false;
        self.connector.disconnect().await
    }
}
