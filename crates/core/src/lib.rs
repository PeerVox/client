//! Types métier et stores en mémoire (mono-instance, sans persistance disque).
pub mod auth;
pub mod channel;
pub mod message;
pub mod origin;
pub mod space;
pub use auth::{Auth, AuthStore};
pub use channel::{Channel, ChannelKind, ChannelStore};
pub use message::{Message, MessageStore};
pub use origin::{Origin, OriginError};
pub use space::{Space, SpaceStore};
