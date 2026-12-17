use crate::{
    chat::{MessageWithUser, ReactionWire},
    embed::EmbedWire,
    error::ErrorCode,
    notification::NotificationSettingWire,
    secret::Secret,
    social::{FriendRequestWire, FriendWire},
    user::User,
};
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::collections::BTreeMap;
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ClientKind {
    Web,
    Desktop,
    Mobile,
}
#[derive(Clone, Debug, Serialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum ClientEvent {
    Auth {
        token: Secret<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        client: Option<ClientKind>,
    },
    Ping,
    /// `reaction_add` (types.ts:708), messages d'espace et de DM.
    #[serde(rename_all = "camelCase")]
    ReactionAdd {
        message_id: String,
        emoji: String,
    },
    /// `reaction_remove` (types.ts:709) : ses propres réactions seulement.
    #[serde(rename_all = "camelCase")]
    ReactionRemove {
        message_id: String,
        emoji: String,
    },
    /// `channel_ack` (types.ts:710) : lu jusqu'à `message_id` (snowflake numérique).
    #[serde(rename_all = "camelCase")]
    ChannelAck {
        channel_id: String,
        message_id: String,
    },
    /// `voice_join` (types.ts:702) : le serveur vérifie `CONNECT`, une room par utilisateur.
    #[serde(rename_all = "camelCase")]
    VoiceJoin {
        channel_id: String,
    },
    /// `voice_leave` (types.ts:703).
    VoiceLeave,
    /// `voice_status` (types.ts:716) : le serveur force mute/deafen si restriction d'espace.
    #[serde(rename_all = "camelCase")]
    VoiceStatus {
        is_muted: bool,
        is_deafened: bool,
        is_camera_on: bool,
        is_screen_sharing: bool,
    },
    /// `voice_space_mute` (types.ts:717) : `MUTE_MEMBERS` + hiérarchie.
    #[serde(rename_all = "camelCase")]
    VoiceSpaceMute {
        user_id: String,
        muted: bool,
    },
    /// `voice_space_deafen` (types.ts:718) : `DEAFEN_MEMBERS` + hiérarchie.
    #[serde(rename_all = "camelCase")]
    VoiceSpaceDeafen {
        user_id: String,
        deafened: bool,
    },
    /// `voice_move` (types.ts:719) : `MOVE_MEMBERS` + hiérarchie, salon vocal du même espace.
    #[serde(rename_all = "camelCase")]
    VoiceMove {
        user_id: String,
        target_channel_id: String,
    },
    /// `voice_disconnect` (types.ts:720) : `DISCONNECT_MEMBERS` + hiérarchie.
    #[serde(rename_all = "camelCase")]
    VoiceDisconnect {
        user_id: String,
    },
    /// `presence_update` (types.ts:701) : change le statut choisi ; le serveur le diffuse.
    PresenceUpdate {
        status: crate::presence::ChosenStatus,
    },
    /// `dm_call_start` (types.ts:712) : appel d'un DM (WS uniquement, aucune route REST).
    #[serde(rename_all = "camelCase")]
    DmCallStart {
        dm_channel_id: String,
    },
    /// `dm_call_accept` (types.ts:713) : `dmChannelId` toujours émis (`null` si appel fédéré sans DM local).
    #[serde(rename_all = "camelCase")]
    DmCallAccept {
        dm_channel_id: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        federated_call_id: Option<String>,
    },
    /// `dm_call_reject` (types.ts:714).
    #[serde(rename_all = "camelCase")]
    DmCallReject {
        dm_channel_id: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        federated_call_id: Option<String>,
    },
    /// `dm_call_end` (types.ts:715).
    #[serde(rename_all = "camelCase")]
    DmCallEnd {
        dm_channel_id: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        federated_call_id: Option<String>,
    },
}
/// Identité fédérée (`FederatedIdentity`, types.ts:676).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FederatedIdentity {
    pub home_user_id: String,
    pub home_instance: String,
}
/// Échec de relais d'appel (`DmCallUndeliverableFailure`, types.ts:686).
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CallFailure {
    pub reason: String,
    #[serde(default)]
    pub peer_origin: Option<String>,
    #[serde(default)]
    pub peer_label: Option<String>,
    #[serde(default)]
    pub affected_user_ids: Vec<String>,
}
/// Indicateurs d'un participant vocal (`voice_status_update`, `ready.voiceUserStates`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VoiceFlags {
    #[serde(default)]
    pub is_muted: bool,
    #[serde(default)]
    pub is_deafened: bool,
    #[serde(default)]
    pub is_camera_on: bool,
    #[serde(default)]
    pub is_screen_sharing: bool,
}
/// Restrictions d'espace d'un utilisateur (`ready.spaceVoiceStates`, `space_voice_state`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceVoiceFlags {
    #[serde(default)]
    pub space_muted: bool,
    #[serde(default)]
    pub space_deafened: bool,
    #[serde(default)]
    pub permission_muted: bool,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoiceAction {
    Join,
    Leave,
}
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Ready {
    pub user: User,
    #[serde(default)]
    pub spaces: Vec<Value>,
    #[serde(default)]
    pub dm_channels: Vec<Value>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}
impl Ready {
    pub fn into_box(self) -> Box<Ready> {
        Box::new(self)
    }
}
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WsError {
    pub message: String,
    #[serde(default)]
    pub code: Option<ErrorCode>,
    #[serde(default)]
    pub details: Option<BTreeMap<String, Value>>,
    #[serde(default)]
    pub dm_channel_id: Option<String>,
}
#[derive(Clone, Debug)]
pub enum ServerEvent {
    Ready(Box<Ready>),
    Pong,
    Error(WsError),
    /// `message_created` (types.ts:741).
    MessageCreated(Box<MessageWithUser>),
    /// `message_updated` (types.ts:742).
    MessageUpdated(Box<MessageWithUser>),
    /// `message_deleted` (types.ts:743).
    MessageDeleted {
        message_id: String,
        channel_id: String,
    },
    /// `channel_unread_count` (types.ts:740) : compteurs par canal.
    ChannelUnreadCount(BTreeMap<String, u32>),
    /// `reaction_added` (types.ts:755) : `reaction` = `Reaction` (types.ts:501, avec `user`).
    ReactionAdded {
        message_id: String,
        reaction: Box<ReactionWire>,
    },
    /// `reaction_removed` (types.ts:756).
    ReactionRemoved {
        message_id: String,
        user_id: String,
        emoji: String,
    },
    /// `channel_ack` reçu (sync multi-sessions, types.ts:757).
    ChannelAck {
        channel_id: String,
        message_id: String,
    },
    /// `voice_state_update` (types.ts:746). `elapsed_seconds` : durée d'occupation du salon.
    VoiceStateUpdate {
        channel_id: String,
        user_id: String,
        action: VoiceAction,
        elapsed_seconds: Option<u64>,
    },
    /// `voice_status_update` (types.ts:770) : état effectif (restrictions serveur appliquées).
    VoiceStatusUpdate {
        user_id: String,
        channel_id: String,
        flags: VoiceFlags,
    },
    /// `voice_space_muted` (types.ts:789).
    VoiceSpaceMuted {
        user_id: String,
        channel_id: String,
        space_id: String,
        muted: bool,
    },
    /// `voice_space_deafened` (types.ts:790).
    VoiceSpaceDeafened {
        user_id: String,
        channel_id: String,
        space_id: String,
        deafened: bool,
    },
    /// `voice_permission_muted` (types.ts:791) : perte de `SPEAK`.
    VoicePermissionMuted {
        user_id: String,
        space_id: String,
        muted: bool,
    },
    /// `voice_moved` (types.ts:792) : reconnexion LiveKit au nouveau salon.
    VoiceMoved {
        user_id: String,
        old_channel_id: String,
        new_channel_id: String,
    },
    /// `voice_disconnected` (types.ts:793) : `reason` = `displaced` | `session_closed` | `rejected`.
    VoiceDisconnected {
        user_id: String,
        channel_id: String,
        reason: Option<String>,
    },
    /// `dm_call_incoming` (types.ts:760). Le jeton LiveKit éventuel (appels fédérés) est un secret.
    DmCallIncoming {
        dm_channel_id: Option<String>,
        federated_call_id: Option<String>,
        caller_id: String,
        caller_name: String,
        call_origin: Option<String>,
        livekit_url: Option<String>,
        livekit_token: Option<Secret<String>>,
    },
    /// `dm_call_accepted` (types.ts:764) : émis à chaque accept, retardataires inclus.
    DmCallAccepted {
        dm_channel_id: Option<String>,
        federated_call_id: Option<String>,
        answered_by: Option<FederatedIdentity>,
    },
    /// `dm_call_rejected` (types.ts:767).
    DmCallRejected {
        dm_channel_id: Option<String>,
        federated_call_id: Option<String>,
    },
    /// `dm_call_ended` (types.ts:768).
    DmCallEnded {
        dm_channel_id: Option<String>,
        federated_call_id: Option<String>,
    },
    /// `dm_call_undeliverable` (types.ts:769) : `terminal` = l'état local doit être détruit.
    DmCallUndeliverable {
        dm_channel_id: Option<String>,
        federated_call_id: String,
        terminal: bool,
        phase: String,
        failures: Vec<CallFailure>,
    },
    /// `peering_subscription_changed` (types.ts:814) : recharger les demandes de pairage.
    PeeringSubscriptionChanged,
    /// `peering_notification_received` (types.ts:815) : `kind` = `approved|denied|expired`.
    PeeringNotificationReceived {
        kind: String,
    },
    /// `federation_peer_rejected` (types.ts:809) : un pair est refusé / à surveiller.
    FederationPeerRejected {
        peer_origin: String,
        peer_label: Option<String>,
        reason: String,
        reason_code: Option<String>,
    },
    /// `federation_peer_active` (types.ts:810).
    FederationPeerActive {
        peer_origin: String,
    },
    /// `federation_peer_reset_detected` (types.ts:812) : l'epoch d'un pair a changé
    /// (réinstallation). Réservé aux admins côté serveur.
    FederationPeerResetDetected {
        origin: String,
    },
    /// `space_layout_updated` (types.ts:800) : disposition modifiée depuis un autre onglet.
    /// `updated_at` absent = 0 (comparaison LWW).
    SpaceLayoutUpdated {
        layout: Vec<crate::SpaceLayoutItem>,
        folders: Vec<crate::SpaceFolder>,
        updated_at: Option<i64>,
    },
    /// `federation_approval_request_received` (types.ts:813, admins) : relire la file.
    FederationApprovalRequestReceived {
        origin: String,
        instance_name: Option<String>,
    },
    /// `federation_peers_changed` (types.ts:811, admins) : relire pairs et file.
    FederationPeersChanged,
    /// `embeds_resolved` (types.ts:806) : embeds résolus après coup d'un message d'espace.
    EmbedsResolved {
        message_id: String,
        channel_id: String,
        embeds: Vec<EmbedWire>,
    },
    /// `dm_message_created` (types.ts:750).
    DmMessageCreated(Box<crate::dm::DmMessageWire>),
    /// `dm_message_updated` (types.ts:751).
    DmMessageUpdated(Box<crate::dm::DmMessageWire>),
    /// `dm_message_deleted` (types.ts:752).
    DmMessageDeleted {
        message_id: String,
        dm_channel_id: String,
    },
    /// `dm_channel_created` (types.ts:772) : DM ouvert (ou rouvert) ; `dmChannel` = `DmChannel`.
    DmChannelCreated(Box<crate::dm::DmChannelWire>),
    /// `dm_channel_closed` (types.ts:773) : DM refermé (soft-close) pour cet utilisateur.
    DmChannelClosed {
        dm_channel_id: String,
    },
    /// `dm_embeds_resolved` (types.ts:807).
    DmEmbedsResolved {
        message_id: String,
        dm_channel_id: String,
        embeds: Vec<EmbedWire>,
    },
    /// `notification_settings_updated` (types.ts:804) : poussé à toutes les sessions de
    /// l'utilisateur sur cette instance ; un réglage sans choix restant signifie « supprimé ».
    NotificationSettingsUpdated(Box<NotificationSettingWire>),
    /// `presence_update` (types.ts:745) : diffusé au « profile audience » de l'utilisateur
    /// (amis, co-membres d'espaces et de DM) et à ses propres sessions. `status` reste une
    /// chaîne : une valeur inconnue ne doit pas faire échouer le décodage. Les activités
    /// éventuelles sont ignorées.
    PresenceUpdate {
        user_id: String,
        status: String,
        home_user_id: Option<String>,
        home_instance: Option<String>,
    },
    /// `friend_request_received` (types.ts:758) : demande entrante.
    FriendRequestReceived(Box<FriendRequestWire>),
    /// `friend_request_sent` (types.ts:780) : écho aux autres sessions de l'expéditeur.
    FriendRequestSent(Box<FriendRequestWire>),
    /// `friend_request_accepted` (types.ts:759) : reçu par l'expéditeur.
    FriendRequestAccepted {
        friend: Box<FriendWire>,
        request_id: String,
    },
    /// `friend_request_declined` (types.ts:779) : `user_id` = celui qui a refusé.
    FriendRequestDeclined {
        request_id: String,
        user_id: String,
    },
    /// `friend_request_cancelled` (types.ts:778) : `user_id` = l'expéditeur.
    FriendRequestCancelled {
        request_id: String,
        user_id: String,
    },
    /// `friend_removed` (types.ts:777).
    FriendRemoved {
        user_id: String,
    },
    /// `friend_request_relay_failed` (types.ts:781) : échec de relais fédéré.
    FriendRequestRelayFailed {
        request_id: String,
        reason: String,
        message: String,
        target_handle: String,
    },
    /// `space_voice_state` (types.ts:771) : instantané de la voix d'un espace.
    SpaceVoiceState {
        space_id: String,
        voice_states: BTreeMap<String, Vec<String>>,
        user_states: BTreeMap<String, VoiceFlags>,
        space_flags: BTreeMap<String, SpaceVoiceFlags>,
    },
    Unknown,
}
impl<'de> Deserialize<'de> for ServerEvent {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let v = Value::deserialize(d)?;
        let kind = v.get("type").and_then(Value::as_str).unwrap_or("");
        match kind {
            "ready" => serde_json::from_value(v)
                .map(Self::Ready)
                .map_err(serde::de::Error::custom),
            "pong" => Ok(Self::Pong),
            "error" => serde_json::from_value(v)
                .map(Self::Error)
                .map_err(serde::de::Error::custom),
            "message_created" | "message_updated" => {
                let m = Box::new(field(&v, "message")?);
                Ok(if kind == "message_created" {
                    Self::MessageCreated(m)
                } else {
                    Self::MessageUpdated(m)
                })
            }
            "message_deleted" => Ok(Self::MessageDeleted {
                message_id: field(&v, "messageId")?,
                channel_id: field(&v, "channelId")?,
            }),
            "channel_unread_count" => Ok(Self::ChannelUnreadCount(field(&v, "counts")?)),
            "reaction_added" => Ok(Self::ReactionAdded {
                message_id: field(&v, "messageId")?,
                reaction: Box::new(field(&v, "reaction")?),
            }),
            "reaction_removed" => Ok(Self::ReactionRemoved {
                message_id: field(&v, "messageId")?,
                user_id: field(&v, "userId")?,
                emoji: field(&v, "emoji")?,
            }),
            "channel_ack" => Ok(Self::ChannelAck {
                channel_id: field(&v, "channelId")?,
                message_id: field(&v, "messageId")?,
            }),
            "voice_state_update" => Ok(Self::VoiceStateUpdate {
                channel_id: field(&v, "channelId")?,
                user_id: field(&v, "userId")?,
                action: match v.get("action").and_then(Value::as_str) {
                    Some("join") => VoiceAction::Join,
                    Some("leave") => VoiceAction::Leave,
                    _ => return Err(serde::de::Error::custom("action vocale inconnue")),
                },
                elapsed_seconds: opt(&v, "channelElapsedSeconds"),
            }),
            "voice_status_update" => Ok(Self::VoiceStatusUpdate {
                user_id: field(&v, "userId")?,
                channel_id: field(&v, "channelId")?,
                flags: serde_json::from_value(v.clone()).map_err(serde::de::Error::custom)?,
            }),
            "voice_space_muted" => Ok(Self::VoiceSpaceMuted {
                user_id: field(&v, "userId")?,
                channel_id: field(&v, "channelId")?,
                space_id: field(&v, "spaceId")?,
                muted: field(&v, "muted")?,
            }),
            "voice_space_deafened" => Ok(Self::VoiceSpaceDeafened {
                user_id: field(&v, "userId")?,
                channel_id: field(&v, "channelId")?,
                space_id: field(&v, "spaceId")?,
                deafened: field(&v, "deafened")?,
            }),
            "voice_permission_muted" => Ok(Self::VoicePermissionMuted {
                user_id: field(&v, "userId")?,
                space_id: field(&v, "spaceId")?,
                muted: field(&v, "muted")?,
            }),
            "voice_moved" => Ok(Self::VoiceMoved {
                user_id: field(&v, "userId")?,
                old_channel_id: field(&v, "oldChannelId")?,
                new_channel_id: field(&v, "newChannelId")?,
            }),
            "voice_disconnected" => Ok(Self::VoiceDisconnected {
                user_id: field(&v, "userId")?,
                channel_id: field(&v, "channelId")?,
                reason: opt(&v, "reason"),
            }),
            "dm_call_incoming" => Ok(Self::DmCallIncoming {
                dm_channel_id: opt(&v, "dmChannelId"),
                federated_call_id: opt(&v, "federatedCallId"),
                caller_id: field(&v, "callerId")?,
                caller_name: field(&v, "callerName")?,
                call_origin: opt(&v, "callOrigin"),
                livekit_url: opt(&v, "livekitUrl"),
                livekit_token: opt::<String>(&v, "livekitToken").map(Secret::new),
            }),
            "dm_call_accepted" => Ok(Self::DmCallAccepted {
                dm_channel_id: opt(&v, "dmChannelId"),
                federated_call_id: opt(&v, "federatedCallId"),
                answered_by: opt(&v, "answeredBy"),
            }),
            "dm_call_rejected" => Ok(Self::DmCallRejected {
                dm_channel_id: opt(&v, "dmChannelId"),
                federated_call_id: opt(&v, "federatedCallId"),
            }),
            "dm_call_ended" => Ok(Self::DmCallEnded {
                dm_channel_id: opt(&v, "dmChannelId"),
                federated_call_id: opt(&v, "federatedCallId"),
            }),
            "dm_call_undeliverable" => Ok(Self::DmCallUndeliverable {
                dm_channel_id: opt(&v, "dmChannelId"),
                federated_call_id: field(&v, "federatedCallId")?,
                terminal: field(&v, "terminal")?,
                phase: field(&v, "phase")?,
                failures: field(&v, "failures")?,
            }),
            "peering_subscription_changed" => Ok(Self::PeeringSubscriptionChanged),
            "peering_notification_received" => Ok(Self::PeeringNotificationReceived {
                kind: field(&v, "kind")?,
            }),
            "federation_peer_rejected" => Ok(Self::FederationPeerRejected {
                peer_origin: field(&v, "peerOrigin")?,
                peer_label: opt(&v, "peerLabel"),
                reason: field(&v, "reason")?,
                reason_code: opt(&v, "reasonCode"),
            }),
            "federation_peer_active" => Ok(Self::FederationPeerActive {
                peer_origin: field(&v, "peerOrigin")?,
            }),
            "federation_peer_reset_detected" => Ok(Self::FederationPeerResetDetected {
                origin: field(&v, "origin")?,
            }),
            "space_layout_updated" => Ok(Self::SpaceLayoutUpdated {
                layout: field(&v, "layout")?,
                folders: field(&v, "folders")?,
                updated_at: opt(&v, "updatedAt"),
            }),
            "federation_approval_request_received" => Ok(Self::FederationApprovalRequestReceived {
                origin: field(&v, "origin")?,
                instance_name: opt(&v, "instanceName"),
            }),
            "federation_peers_changed" => Ok(Self::FederationPeersChanged),
            "embeds_resolved" => Ok(Self::EmbedsResolved {
                message_id: field(&v, "messageId")?,
                channel_id: field(&v, "channelId")?,
                embeds: field(&v, "embeds")?,
            }),
            "dm_message_created" | "dm_message_updated" => {
                let m = Box::new(field(&v, "message")?);
                Ok(if kind == "dm_message_created" {
                    Self::DmMessageCreated(m)
                } else {
                    Self::DmMessageUpdated(m)
                })
            }
            "dm_message_deleted" => Ok(Self::DmMessageDeleted {
                message_id: field(&v, "messageId")?,
                dm_channel_id: field(&v, "dmChannelId")?,
            }),
            "dm_channel_created" => Ok(Self::DmChannelCreated(Box::new(field(&v, "dmChannel")?))),
            "dm_channel_closed" => Ok(Self::DmChannelClosed {
                dm_channel_id: field(&v, "dmChannelId")?,
            }),
            "dm_embeds_resolved" => Ok(Self::DmEmbedsResolved {
                message_id: field(&v, "messageId")?,
                dm_channel_id: field(&v, "dmChannelId")?,
                embeds: field(&v, "embeds")?,
            }),
            "notification_settings_updated" => Ok(Self::NotificationSettingsUpdated(Box::new(
                field(&v, "setting")?,
            ))),
            "presence_update" => Ok(Self::PresenceUpdate {
                user_id: field(&v, "userId")?,
                status: field(&v, "status")?,
                home_user_id: opt(&v, "homeUserId"),
                home_instance: opt(&v, "homeInstance"),
            }),
            "friend_request_received" => {
                Ok(Self::FriendRequestReceived(Box::new(field(&v, "request")?)))
            }
            "friend_request_sent" => Ok(Self::FriendRequestSent(Box::new(field(&v, "request")?))),
            "friend_request_accepted" => Ok(Self::FriendRequestAccepted {
                friend: Box::new(field(&v, "friend")?),
                request_id: field(&v, "requestId")?,
            }),
            "friend_request_declined" => Ok(Self::FriendRequestDeclined {
                request_id: field(&v, "requestId")?,
                user_id: field(&v, "userId")?,
            }),
            "friend_request_cancelled" => Ok(Self::FriendRequestCancelled {
                request_id: field(&v, "requestId")?,
                user_id: field(&v, "userId")?,
            }),
            "friend_removed" => Ok(Self::FriendRemoved {
                user_id: field(&v, "userId")?,
            }),
            "friend_request_relay_failed" => Ok(Self::FriendRequestRelayFailed {
                request_id: field(&v, "requestId")?,
                reason: field(&v, "reason")?,
                message: field(&v, "message")?,
                target_handle: field(&v, "targetHandle")?,
            }),
            "space_voice_state" => Ok(Self::SpaceVoiceState {
                space_id: field(&v, "spaceId")?,
                voice_states: field(&v, "voiceStates")?,
                user_states: field(&v, "voiceUserStates")?,
                space_flags: field(&v, "spaceVoiceStates")?,
            }),
            _ => Ok(Self::Unknown),
        }
    }
}
fn opt<T: serde::de::DeserializeOwned>(v: &Value, key: &str) -> Option<T> {
    v.get(key)
        .and_then(|f| serde_json::from_value(f.clone()).ok())
}
fn field<T: serde::de::DeserializeOwned, E: serde::de::Error>(
    v: &Value,
    key: &str,
) -> Result<T, E> {
    let f = v
        .get(key)
        .cloned()
        .ok_or_else(|| E::custom(format!("champ manquant : {key}")))?;
    serde_json::from_value(f).map_err(E::custom)
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn auth_event_shape() {
        let e = ClientEvent::Auth {
            token: Secret::new("t".into()),
            client: Some(ClientKind::Desktop),
        };
        assert_eq!(
            serde_json::to_string(&e).unwrap(),
            r#"{"type":"auth","token":"t","client":"desktop"}"#
        )
    }
    #[test]
    fn ping_shape() {
        assert_eq!(
            serde_json::to_string(&ClientEvent::Ping).unwrap(),
            r#"{"type":"ping"}"#
        )
    }
    #[test]
    fn dm_events_are_typed() {
        let m = r#"{"id":"9","dmChannelId":"3","userId":"7","content":"salut","createdAt":5}"#;
        let created: ServerEvent =
            serde_json::from_str(&format!(r#"{{"type":"dm_message_created","message":{m}}}"#))
                .unwrap();
        assert!(
            matches!(&created, ServerEvent::DmMessageCreated(w) if w.id == "9" && w.dm_channel_id == "3")
        );
        let updated: ServerEvent =
            serde_json::from_str(&format!(r#"{{"type":"dm_message_updated","message":{m}}}"#))
                .unwrap();
        assert!(matches!(updated, ServerEvent::DmMessageUpdated(_)));
        let deleted: ServerEvent = serde_json::from_str(
            r#"{"type":"dm_message_deleted","messageId":"9","dmChannelId":"3"}"#,
        )
        .unwrap();
        assert!(
            matches!(deleted, ServerEvent::DmMessageDeleted { message_id, dm_channel_id } if message_id == "9" && dm_channel_id == "3")
        );
        let ch: ServerEvent = serde_json::from_str(
            r#"{"type":"dm_channel_created","dmChannel":{"id":"3","createdAt":1,"members":[]}}"#,
        )
        .unwrap();
        assert!(matches!(ch, ServerEvent::DmChannelCreated(c) if c.id == "3"));
        let closed: ServerEvent =
            serde_json::from_str(r#"{"type":"dm_channel_closed","dmChannelId":"3"}"#).unwrap();
        assert!(
            matches!(closed, ServerEvent::DmChannelClosed { dm_channel_id } if dm_channel_id == "3")
        );
    }
    #[test]
    fn unknown_event_tolerated() {
        assert!(matches!(
            serde_json::from_str::<ServerEvent>(r#"{"type":"new_event"}"#).unwrap(),
            ServerEvent::Unknown
        ))
    }
    #[test]
    fn ready_preserves_extra() {
        let e:ServerEvent=serde_json::from_str(r#"{"type":"ready","user":{"id":"1","username":"u","status":"offline"},"unreadCounts":{"x":2}}"#).unwrap();
        if let ServerEvent::Ready(r) = e {
            assert_eq!(r.extra["unreadCounts"]["x"], 2)
        } else {
            panic!("ready")
        }
    }
    #[test]
    fn error_with_code() {
        assert!(matches!(
            serde_json::from_str::<ServerEvent>(
                r#"{"type":"error","message":"no","code":"forbidden"}"#
            )
            .unwrap(),
            ServerEvent::Error(_)
        ))
    }
    #[test]
    fn pong_event() {
        assert!(matches!(
            serde_json::from_str::<ServerEvent>(r#"{"type":"pong"}"#).unwrap(),
            ServerEvent::Pong
        ))
    }
    fn ev(j: &str) -> ServerEvent {
        serde_json::from_str(j).unwrap()
    }
    #[test]
    fn channel_ack_client_shape() {
        let j = serde_json::to_string(&ClientEvent::ChannelAck {
            channel_id: "1".into(),
            message_id: "2".into(),
        })
        .unwrap();
        assert_eq!(
            j,
            r#"{"type":"channel_ack","channelId":"1","messageId":"2"}"#
        );
    }
    #[test]
    fn message_events_parse() {
        let m = r#""message":{"id":"5","channelId":"10","userId":"7","content":"a"}"#;
        assert!(
            matches!(ev(&format!(r#"{{"type":"message_created",{m}}}"#)), ServerEvent::MessageCreated(x) if x.id == "5")
        );
        assert!(matches!(
            ev(&format!(r#"{{"type":"message_updated",{m}}}"#)),
            ServerEvent::MessageUpdated(_)
        ));
        assert!(matches!(
            ev(r#"{"type":"message_deleted","messageId":"5","channelId":"10"}"#),
            ServerEvent::MessageDeleted { message_id, .. } if message_id == "5"
        ));
    }
    #[test]
    fn unread_and_ack_events_parse() {
        assert!(matches!(
            ev(r#"{"type":"channel_unread_count","counts":{"10":3}}"#),
            ServerEvent::ChannelUnreadCount(c) if c["10"] == 3
        ));
        assert!(matches!(
            ev(r#"{"type":"channel_ack","channelId":"1","messageId":"2"}"#),
            ServerEvent::ChannelAck { .. }
        ));
    }
    #[test]
    fn malformed_known_event_is_an_error() {
        assert!(serde_json::from_str::<ServerEvent>(r#"{"type":"message_created"}"#).is_err());
    }
    #[test]
    fn reaction_events_roundtrip_shapes() {
        let add = serde_json::to_string(&ClientEvent::ReactionAdd {
            message_id: "5".into(),
            emoji: "👍".into(),
        })
        .unwrap();
        assert_eq!(
            add,
            r#"{"type":"reaction_add","messageId":"5","emoji":"👍"}"#
        );
        let rm = serde_json::to_string(&ClientEvent::ReactionRemove {
            message_id: "5".into(),
            emoji: "👍".into(),
        })
        .unwrap();
        assert_eq!(
            rm,
            r#"{"type":"reaction_remove","messageId":"5","emoji":"👍"}"#
        );
        assert!(matches!(
            ev(r#"{"type":"reaction_added","messageId":"5","reaction":{"id":"r","messageId":"5","userId":"7","emoji":"👍","createdAt":1}}"#),
            ServerEvent::ReactionAdded { reaction, .. } if reaction.user_id == "7"
        ));
        assert!(matches!(
            ev(r#"{"type":"reaction_removed","messageId":"5","userId":"7","emoji":"👍"}"#),
            ServerEvent::ReactionRemoved { emoji, .. } if emoji == "👍"
        ));
    }

    #[test]
    fn voice_client_event_shapes() {
        let j = |e| serde_json::to_string(&e).unwrap();
        assert_eq!(
            j(ClientEvent::VoiceJoin {
                channel_id: "5".into()
            }),
            r#"{"type":"voice_join","channelId":"5"}"#
        );
        assert_eq!(j(ClientEvent::VoiceLeave), r#"{"type":"voice_leave"}"#);
        assert_eq!(
            j(ClientEvent::VoiceStatus {
                is_muted: true,
                is_deafened: false,
                is_camera_on: false,
                is_screen_sharing: true
            }),
            r#"{"type":"voice_status","isMuted":true,"isDeafened":false,"isCameraOn":false,"isScreenSharing":true}"#
        );
        assert_eq!(
            j(ClientEvent::VoiceSpaceMute {
                user_id: "7".into(),
                muted: true
            }),
            r#"{"type":"voice_space_mute","userId":"7","muted":true}"#
        );
        assert_eq!(
            j(ClientEvent::VoiceSpaceDeafen {
                user_id: "7".into(),
                deafened: false
            }),
            r#"{"type":"voice_space_deafen","userId":"7","deafened":false}"#
        );
        assert_eq!(
            j(ClientEvent::VoiceMove {
                user_id: "7".into(),
                target_channel_id: "9".into()
            }),
            r#"{"type":"voice_move","userId":"7","targetChannelId":"9"}"#
        );
        assert_eq!(
            j(ClientEvent::VoiceDisconnect {
                user_id: "7".into()
            }),
            r#"{"type":"voice_disconnect","userId":"7"}"#
        );
    }
    #[test]
    fn voice_server_events_parse() {
        assert!(matches!(
            ev(
                r#"{"type":"voice_state_update","channelId":"5","userId":"7","action":"join","channelElapsedSeconds":12}"#
            ),
            ServerEvent::VoiceStateUpdate {
                action: VoiceAction::Join,
                elapsed_seconds: Some(12),
                ..
            }
        ));
        assert!(matches!(
            ev(r#"{"type":"voice_state_update","channelId":"5","userId":"7","action":"leave"}"#),
            ServerEvent::VoiceStateUpdate {
                action: VoiceAction::Leave,
                elapsed_seconds: None,
                ..
            }
        ));
        assert!(serde_json::from_str::<ServerEvent>(
            r#"{"type":"voice_state_update","channelId":"5","userId":"7","action":"x"}"#
        )
        .is_err());
        assert!(matches!(
            ev(r#"{"type":"voice_status_update","userId":"7","channelId":"5","isMuted":true,"isDeafened":false,"isCameraOn":true,"isScreenSharing":false}"#),
            ServerEvent::VoiceStatusUpdate { flags, .. } if flags.is_muted && flags.is_camera_on && !flags.is_deafened
        ));
        assert!(matches!(
            ev(
                r#"{"type":"voice_space_muted","userId":"7","channelId":"5","spaceId":"1","muted":true}"#
            ),
            ServerEvent::VoiceSpaceMuted { muted: true, .. }
        ));
        assert!(matches!(
            ev(
                r#"{"type":"voice_space_deafened","userId":"7","channelId":"5","spaceId":"1","deafened":true}"#
            ),
            ServerEvent::VoiceSpaceDeafened { deafened: true, .. }
        ));
        assert!(matches!(
            ev(r#"{"type":"voice_permission_muted","userId":"7","spaceId":"1","muted":true}"#),
            ServerEvent::VoicePermissionMuted { muted: true, .. }
        ));
        assert!(matches!(
            ev(r#"{"type":"voice_moved","userId":"7","oldChannelId":"5","newChannelId":"6"}"#),
            ServerEvent::VoiceMoved { new_channel_id, .. } if new_channel_id == "6"
        ));
        assert!(matches!(
            ev(r#"{"type":"voice_disconnected","userId":"7","channelId":"5","reason":"displaced"}"#),
            ServerEvent::VoiceDisconnected { reason: Some(r), .. } if r == "displaced"
        ));
        assert!(matches!(
            ev(r#"{"type":"voice_disconnected","userId":"7","channelId":"5"}"#),
            ServerEvent::VoiceDisconnected { reason: None, .. }
        ));
        assert!(matches!(
            ev(r#"{"type":"space_voice_state","spaceId":"1","voiceStates":{"5":["7"]},"voiceChannelElapsedSeconds":{},"voiceUserStates":{"7":{"isMuted":true,"isDeafened":false,"isCameraOn":false,"isScreenSharing":false}},"spaceVoiceStates":{"1:7":{"spaceMuted":true,"spaceDeafened":false,"permissionMuted":false}}}"#),
            ServerEvent::SpaceVoiceState { voice_states, user_states, space_flags, .. }
                if voice_states["5"] == ["7"] && user_states["7"].is_muted && space_flags["1:7"].space_muted
        ));
    }

    #[test]
    fn dm_call_client_event_shapes() {
        let j = |e| serde_json::to_string(&e).unwrap();
        assert_eq!(
            j(ClientEvent::DmCallStart {
                dm_channel_id: "3".into()
            }),
            r#"{"type":"dm_call_start","dmChannelId":"3"}"#
        );
        assert_eq!(
            j(ClientEvent::DmCallAccept {
                dm_channel_id: Some("3".into()),
                federated_call_id: None
            }),
            r#"{"type":"dm_call_accept","dmChannelId":"3"}"#
        );
        assert_eq!(
            j(ClientEvent::DmCallReject {
                dm_channel_id: None,
                federated_call_id: Some("f1".into())
            }),
            r#"{"type":"dm_call_reject","dmChannelId":null,"federatedCallId":"f1"}"#
        );
        assert_eq!(
            j(ClientEvent::DmCallEnd {
                dm_channel_id: Some("3".into()),
                federated_call_id: None
            }),
            r#"{"type":"dm_call_end","dmChannelId":"3"}"#
        );
    }
    #[test]
    fn dm_call_server_events_parse() {
        let e = ev(
            r#"{"type":"dm_call_incoming","dmChannelId":"3","callerId":"7","callerName":"alice","livekitToken":"jwt.secret","livekitUrl":"wss://lk"}"#,
        );
        assert!(
            matches!(&e, ServerEvent::DmCallIncoming { dm_channel_id: Some(d), caller_name, livekit_url: Some(_), .. } if d == "3" && caller_name == "alice")
        );
        assert!(
            !format!("{e:?}").contains("jwt.secret"),
            "jeton masqué dans Debug"
        );
        assert!(matches!(
            ev(r#"{"type":"dm_call_incoming","dmChannelId":null,"federatedCallId":"f1","callerId":"7","callerName":"a"}"#),
            ServerEvent::DmCallIncoming { dm_channel_id: None, federated_call_id: Some(f), livekit_token: None, .. } if f == "f1"
        ));
        assert!(matches!(
            ev(r#"{"type":"dm_call_accepted","dmChannelId":"3","answeredBy":{"homeUserId":"u","homeInstance":"h.example"}}"#),
            ServerEvent::DmCallAccepted { answered_by: Some(a), .. } if a.home_instance == "h.example"
        ));
        assert!(matches!(
            ev(r#"{"type":"dm_call_accepted","dmChannelId":"3"}"#),
            ServerEvent::DmCallAccepted {
                answered_by: None,
                ..
            }
        ));
        assert!(matches!(
            ev(r#"{"type":"dm_call_rejected","dmChannelId":"3"}"#),
            ServerEvent::DmCallRejected { .. }
        ));
        assert!(matches!(
            ev(r#"{"type":"dm_call_ended","dmChannelId":"3"}"#),
            ServerEvent::DmCallEnded { .. }
        ));
        assert!(matches!(
            ev(r#"{"type":"dm_call_undeliverable","dmChannelId":null,"federatedCallId":"f1","terminal":true,"phase":"start","failures":[{"reason":"peer_rejected","peerOrigin":"https://p","affectedUserIds":["9"]}]}"#),
            ServerEvent::DmCallUndeliverable { terminal: true, failures, .. } if failures[0].reason == "peer_rejected" && failures[0].affected_user_ids == ["9"]
        ));
    }

    #[test]
    fn friend_server_events_parse() {
        let req = r#"{"id":"9","fromId":"1","toId":"2","status":"pending","createdAt":5}"#;
        assert!(
            matches!(ev(&format!(r#"{{"type":"friend_request_received","request":{req}}}"#)), ServerEvent::FriendRequestReceived(r) if r.id == "9")
        );
        assert!(matches!(
            ev(&format!(
                r#"{{"type":"friend_request_sent","request":{req}}}"#
            )),
            ServerEvent::FriendRequestSent(_)
        ));
        assert!(matches!(
            ev(r#"{"type":"friend_request_accepted","requestId":"9","friend":{"id":"2","username":"b","status":"online","addedAt":7}}"#),
            ServerEvent::FriendRequestAccepted { friend, request_id } if friend.added_at == 7 && request_id == "9"
        ));
        assert!(matches!(
            ev(r#"{"type":"friend_request_declined","requestId":"9","userId":"2"}"#),
            ServerEvent::FriendRequestDeclined { .. }
        ));
        assert!(matches!(
            ev(r#"{"type":"friend_request_cancelled","requestId":"9","userId":"1"}"#),
            ServerEvent::FriendRequestCancelled { .. }
        ));
        assert!(
            matches!(ev(r#"{"type":"friend_removed","userId":"2"}"#), ServerEvent::FriendRemoved { user_id } if user_id == "2")
        );
        assert!(matches!(
            ev(r#"{"type":"friend_request_relay_failed","requestId":"9","reason":"peer_rejected","message":"m","targetHandle":"b@x"}"#),
            ServerEvent::FriendRequestRelayFailed { reason, .. } if reason == "peer_rejected"
        ));
        assert!(serde_json::from_str::<ServerEvent>(r#"{"type":"friend_removed"}"#).is_err());
    }

    #[test]
    fn presence_events() {
        assert_eq!(
            serde_json::to_string(&ClientEvent::PresenceUpdate {
                status: crate::presence::ChosenStatus::Idle
            })
            .unwrap(),
            r#"{"type":"presence_update","status":"idle"}"#
        );
        assert!(matches!(
            ev(r#"{"type":"presence_update","userId":"7","status":"dnd","activities":[{"type":"playing","name":"x"}],"homeUserId":"h","homeInstance":"x.org"}"#),
            ServerEvent::PresenceUpdate { user_id, status, home_instance: Some(i), .. } if user_id == "7" && status == "dnd" && i == "x.org"
        ));
        assert!(matches!(
            ev(
                r#"{"type":"presence_update","userId":"7","status":"offline","homeUserId":null,"homeInstance":null}"#
            ),
            ServerEvent::PresenceUpdate {
                home_user_id: None,
                ..
            }
        ));
        assert!(serde_json::from_str::<ServerEvent>(
            r#"{"type":"presence_update","status":"online"}"#
        )
        .is_err());
    }

    #[test]
    fn notification_settings_event() {
        assert!(matches!(
            ev(r#"{"type":"notification_settings_updated","setting":{"spaceId":"1","channelId":"7","level":"nothing","muted":false,"mutedUntil":null,"updatedAt":9}}"#),
            ServerEvent::NotificationSettingsUpdated(s) if s.channel_id.as_deref() == Some("7")
        ));
        assert!(
            serde_json::from_str::<ServerEvent>(r#"{"type":"notification_settings_updated"}"#)
                .is_err()
        );
    }

    #[test]
    fn embeds_resolved_events() {
        assert!(matches!(
            ev(r#"{"type":"embeds_resolved","messageId":"5","channelId":"10","embeds":[{"url":"https://x","embedType":"generic","title":"t"}]}"#),
            ServerEvent::EmbedsResolved { embeds, .. } if embeds[0].title.as_deref() == Some("t")
        ));
        assert!(matches!(
            ev(r#"{"type":"dm_embeds_resolved","messageId":"5","dmChannelId":"3","embeds":[]}"#),
            ServerEvent::DmEmbedsResolved { dm_channel_id, .. } if dm_channel_id == "3"
        ));
        let m = r#"{"type":"message_created","message":{"id":"5","channelId":"10","userId":"7","embeds":[{"url":"https://x"}]}}"#;
        assert!(matches!(ev(m), ServerEvent::MessageCreated(x) if x.embeds.len() == 1));
    }

    #[test]
    fn federation_peer_events() {
        assert!(matches!(
            ev(r#"{"type":"federation_peer_rejected","peerOrigin":"https://p.example","reason":"x","reasonCode":"peer_reset_detected","affectedContexts":[]}"#),
            ServerEvent::FederationPeerRejected { reason_code: Some(c), peer_label: None, .. } if c == "peer_reset_detected"
        ));
        assert!(matches!(
            ev(r#"{"type":"federation_peer_active","peerOrigin":"https://p.example"}"#),
            ServerEvent::FederationPeerActive { peer_origin } if peer_origin == "https://p.example"
        ));
        assert!(matches!(
            ev(r#"{"type":"federation_peer_reset_detected","origin":"https://p.example"}"#),
            ServerEvent::FederationPeerResetDetected { origin } if origin == "https://p.example"
        ));
    }

    #[test]
    fn space_layout_updated_event() {
        assert!(matches!(
            ev(r#"{"type":"space_layout_updated","layout":[{"t":"s","id":"1"}],"folders":[]}"#),
            ServerEvent::SpaceLayoutUpdated { layout, updated_at: None, .. } if layout.len() == 1
        ));
        assert!(matches!(
            ev(r#"{"type":"space_layout_updated","layout":[],"folders":[],"updatedAt":5}"#),
            ServerEvent::SpaceLayoutUpdated {
                updated_at: Some(5),
                ..
            }
        ));
    }

    #[test]
    fn admin_federation_events() {
        assert!(matches!(
            ev(r#"{"type":"federation_approval_request_received","origin":"https://a.example"}"#),
            ServerEvent::FederationApprovalRequestReceived {
                instance_name: None,
                ..
            }
        ));
        assert!(matches!(
            ev(r#"{"type":"federation_peers_changed"}"#),
            ServerEvent::FederationPeersChanged
        ));
    }

    #[test]
    fn peering_events() {
        assert!(matches!(
            ev(r#"{"type":"peering_subscription_changed"}"#),
            ServerEvent::PeeringSubscriptionChanged
        ));
        assert!(matches!(
            ev(r#"{"type":"peering_notification_received","kind":"denied"}"#),
            ServerEvent::PeeringNotificationReceived { kind } if kind == "denied"
        ));
    }
}
