//! Types métier, stores en mémoire (mono-instance, sans persistance disque)
//! et port réseau (`Backend`).
pub mod auth;
pub mod backend;
pub mod category;
pub mod channel;
pub mod dm;
pub mod dm_call;
pub mod embed;
pub mod gate;
pub mod hierarchy;
pub mod i18n;
pub mod ingest;
pub mod instances;
pub mod invite;
pub mod jump;
pub mod layout;
pub mod message;
pub mod notify;
pub mod origin;
pub mod presence;
pub mod social;
pub mod sounds;
pub mod space;
pub mod unread;
pub mod update;
pub mod voice;
pub use auth::{Auth, AuthStore};
pub use backend::{Backend, BoxFut, Connector, Credentials, ExploreEntry, Session, PAGE_SIZE};
pub use category::{Category, CategoryStore};
pub use channel::{Channel, ChannelKind, ChannelStore};
pub use dm::{
    dm_channel_from_value, dm_channel_from_wire, dm_message_from_wire, DmChannel, DmMember, DmStore,
};
pub use dm_call::{
    accept_event, end_event, reject_event, start_event, CallError, CallState, DmCall, DmCallStore,
};
pub use embed::{
    embed_from_wire, embed_view, embeds_from_wire, safe_http_url, Embed, EmbedKind, EmbedView,
};
pub use gate::{channel_permissions, ChannelGate};
pub use hierarchy::{can_act_on_member, can_manage_role_at, top_role_position, HierarchyStanding};
pub use i18n::{describe_error, Lang, Translator};
pub use ingest::{message_from_wire, Stores};
pub use instances::{
    host_of, ChannelOrigins, EpochGuard, EpochVerdict, FederationStore, InstanceInfo,
    InstanceStatus, InstanceStore, OriginAwareRouting, OriginRouter, PeerNotice,
};
pub use invite::{parse_invite, Invite, InviteError};
pub use jump::{jump_to_message, relative_position, JumpToMessage};
pub use layout::{LwwOutcome, SpaceLayout, SpaceLayoutStore};
pub use message::{Message, MessageStore};
pub use notify::{
    is_alert_allowed, is_message_alert, mentions_user, Alert, AlertKind, AlertQueue, ChannelPolicy,
    MessageAlertInput, MessageMentions, NotificationSetting, NotificationStore,
};
pub use origin::{Origin, OriginError};
pub use presence::{PresenceStatus, PresenceStore};
pub use social::{friend_from_wire, Friend, PendingRequest, SocialStore};
pub use sounds::{
    plan_cue, sfx_volume, voice_state_cue, AudioCue, Cue, MuteState, SFX_BASE_VOLUME,
};
pub use space::{Space, SpaceStore};
pub use unread::UnreadStore;
pub use update::{check as check_update, Release, UpdateCapability, UpdateStatus, Version};
pub use voice::{
    join_event, leave_event, status_event, Moderation, Restrictions, VoiceError, VoiceState,
    VoiceStore,
};
