//! Port vers le réseau : `ui` ne dépend pas de `transport` (ADR-0002).
use crate::{Auth, DmChannel, Message, Stores};
use bs_protocol::{ChosenStatus, ClientEvent, Secret, Snowflake, SpaceWire};
use std::{future::Future, pin::Pin, sync::Arc};

pub type BoxFut<T> = Pin<Box<dyn Future<Output = T> + Send>>;

/// Taille de page de l'historique (défaut serveur : 50, borné à 1-100).
pub const PAGE_SIZE: u32 = 50;

/// Espace proposé par la découverte (`GET /api/spaces/explore`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ExploreEntry {
    pub id: Snowflake,
    pub name: String,
    pub members: u64,
    /// `public` (rejoindre directement) ou `request` (sur demande).
    pub visibility: String,
    pub joined: bool,
}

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
    /// `POST /api/dm/:id/messages`. Jamais rejoué : le serveur n'a pas d'idempotence.
    fn send_dm_message(&self, dm: Snowflake, content: String) -> BoxFut<Result<Message, String>>;
    /// `GET /api/dm/:id/messages?before=` (même pagination que les canaux, ordre chronologique).
    fn load_dm_messages(
        &self,
        dm: Snowflake,
        before: Option<Snowflake>,
    ) -> BoxFut<Result<Vec<Message>, String>>;
    /// `POST /api/dm {userId}` : ouvre (ou rouvre) le DM 1-to-1 avec un utilisateur local.
    fn open_dm(&self, user: Snowflake) -> BoxFut<Result<DmChannel, String>>;
    /// `POST /api/spaces/:id/invite` : code d'invitation de l'espace.
    fn create_invite(&self, space: Snowflake) -> BoxFut<Result<String, String>>;
    /// `POST /api/spaces/join {inviteCode}` ; renvoie l'espace avec ses canaux.
    fn join_by_code(&self, code: String) -> BoxFut<Result<SpaceWire, String>>;
    /// `POST /api/spaces/:id/public-join` ; renvoie l'espace avec ses canaux.
    fn public_join(&self, space: Snowflake) -> BoxFut<Result<SpaceWire, String>>;
    /// `GET /api/spaces/explore?q=`.
    fn explore(&self, query: String) -> BoxFut<Result<Vec<ExploreEntry>, String>>;
    /// `POST /api/dm/group` : groupe de 2 à 9 amis (+ soi).
    fn create_group_dm(&self, users: Vec<Snowflake>) -> BoxFut<Result<DmChannel, String>>;
    /// `PATCH /api/users/@me {status}` : statut choisi (online, idle, dnd).
    fn set_status(&self, status: ChosenStatus) -> BoxFut<Result<(), String>>;
    /// Envoie un événement client WS (`voice_join`, `voice_leave`, `voice_status`…). Échoue si
    /// la connexion est coupée ou saturée : un événement perdu n'est pas rejoué.
    fn send_event(&self, event: ClientEvent) -> Result<(), String>;
    /// Un moteur audio/vidéo est disponible. Sans lui, rejoindre un salon vocal annoncerait une
    /// présence que personne n'entend : l'UI ne le propose pas.
    fn media_available(&self) -> bool;
    /// `channel_ack` WS, au mieux (non bloquant, perdu si hors ligne).
    fn ack(&self, channel: Snowflake, message: Snowflake);
}

/// Identifiants saisis sur l'écran de connexion. Le mot de passe n'apparaît jamais dans `Debug`.
#[derive(Clone, Debug)]
pub struct Credentials {
    /// Adresse de l'instance (hôte ou URL, interprétée par le connecteur).
    pub instance: String,
    pub username: String,
    pub password: Secret<String>,
    /// Jeton d'invitation (inscription seulement).
    pub invite: Option<String>,
}

/// Session ouverte : stores alimentés par la connexion WS, port réseau authentifié.
#[derive(Clone)]
pub struct Session {
    pub auth: Auth,
    pub stores: Stores,
    pub backend: Arc<dyn Backend>,
    /// Ferme la connexion WS (appelé à la déconnexion).
    pub shutdown: Arc<dyn Fn() + Send + Sync>,
}

/// Port d'authentification : ouvre une session depuis des identifiants. Le jeton reste dans la
/// session (mémoire) ; sa persistance est l'affaire de `secrets`, pas de l'UI.
pub trait Connector: Send + Sync + 'static {
    /// `POST /api/auth/login` puis connexion WS jusqu'au `ready`.
    fn login(&self, creds: Credentials) -> BoxFut<Result<Session, String>>;
    /// `POST /api/auth/register` puis connexion WS jusqu'au `ready`.
    fn register(&self, creds: Credentials) -> BoxFut<Result<Session, String>>;
}
