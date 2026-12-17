//! Types métier, stores en mémoire (mono-instance, sans persistance disque)
//! et port réseau (`Backend`).
pub mod auth;
pub mod backend;
pub mod channel;
pub mod gate;
pub mod ingest;
pub mod invite;
pub mod message;
pub mod origin;
pub mod space;
pub mod unread;
pub use auth::{Auth, AuthStore};
pub use backend::{Backend, BoxFut, PAGE_SIZE};
pub use channel::{Channel, ChannelKind, ChannelStore};
pub use gate::{channel_permissions, ChannelGate};
pub use ingest::{message_from_wire, Stores};
pub use invite::{parse_invite, Invite, InviteError};
pub use message::{Message, MessageStore};
pub use origin::{Origin, OriginError};
pub use space::{Space, SpaceStore};
pub use unread::UnreadStore;
