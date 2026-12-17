//! Types métier, stores en mémoire (mono-instance, sans persistance disque)
//! et port réseau (`Backend`).
pub mod auth;
pub mod backend;
pub mod channel;
pub mod gate;
pub mod hierarchy;
pub mod ingest;
pub mod invite;
pub mod message;
pub mod origin;
pub mod space;
pub mod unread;
pub mod voice;
pub use auth::{Auth, AuthStore};
pub use backend::{Backend, BoxFut, PAGE_SIZE};
pub use channel::{Channel, ChannelKind, ChannelStore};
pub use gate::{channel_permissions, ChannelGate};
pub use hierarchy::{can_act_on_member, can_manage_role_at, top_role_position, HierarchyStanding};
pub use ingest::{message_from_wire, Stores};
pub use invite::{parse_invite, Invite, InviteError};
pub use message::{Message, MessageStore};
pub use origin::{Origin, OriginError};
pub use space::{Space, SpaceStore};
pub use unread::UnreadStore;
pub use voice::{
    join_event, leave_event, status_event, Moderation, Restrictions, VoiceError, VoiceState,
    VoiceStore,
};
