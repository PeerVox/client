//! Port vers le réseau : `ui` ne dépend pas de `transport` (ADR-0002).
use crate::Message;
use bs_protocol::Snowflake;
use std::{future::Future, pin::Pin};

pub type BoxFut<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// Taille de page de l'historique (défaut serveur : 50, borné à 1-100).
pub const PAGE_SIZE: u32 = 50;

pub trait Backend: Send + Sync + 'static {
    /// `POST /api/channels/:id/messages`.
    fn send_message(&self, channel: Snowflake, content: String) -> BoxFut<Result<Message, String>>;
    /// `GET /api/channels/:id/messages?before=` ; `before = None` : les plus récents.
    /// Résultat trié du plus ancien au plus récent.
    fn load_messages(
        &self,
        channel: Snowflake,
        before: Option<Snowflake>,
    ) -> BoxFut<Result<Vec<Message>, String>>;
    /// `GET /api/channels/:id/messages/around?messageId=` : fenêtre centrée sur `message`,
    /// du plus ancien au plus récent (saut vers un message, ex. depuis un résultat de recherche).
    fn load_around(
        &self,
        channel: Snowflake,
        message: Snowflake,
    ) -> BoxFut<Result<Vec<Message>, String>>;
    /// `channel_ack` WS, au mieux (non bloquant, perdu si hors ligne).
    fn ack(&self, channel: Snowflake, message: Snowflake);
}
