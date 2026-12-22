//! Alimentation des stores depuis `ready` et les événements WS.
use crate::dm_call::{CallState, DmCall, DmCallStore};
use crate::notify::NotificationStore;
use crate::presence::PresenceStore;
use crate::social::{friend_from_wire, SocialStore};
use crate::{
    Channel, ChannelKind, ChannelStore, Message, MessageStore, Space, SpaceStore, UnreadStore,
    VoiceStore,
};
use bs_protocol::{
    ChannelWire, MessageWithUser, PermissionBits, Ready, ServerEvent, Snowflake, SpaceWire,
    UserStatus, VoiceAction,
};
use std::collections::BTreeMap;

/// Tous les stores de chat, partageables (clones = même état).
#[derive(Clone, Default)]
pub struct Stores {
    pub spaces: SpaceStore,
    pub channels: ChannelStore,
    pub categories: crate::category::CategoryStore,
    pub messages: MessageStore,
    pub unread: UnreadStore,
    pub voice: VoiceStore,
    pub dm_calls: DmCallStore,
    pub dms: crate::dm::DmStore,
    pub alerts: crate::notify::AlertQueue,
    pub social: SocialStore,
    pub presence: PresenceStore,
    pub notifications: NotificationStore,
    pub federation: crate::instances::FederationStore,
    pub layout: crate::layout::SpaceLayoutStore,
}

fn sf(s: &str) -> Option<Snowflake> {
    Snowflake::parse(s).ok()
}

pub fn message_from_wire(m: &MessageWithUser) -> Option<Message> {
    Some(Message {
        id: sf(&m.id)?,
        channel_id: sf(&m.channel_id)?,
        user_id: sf(&m.user_id)?,
        content: m.content.clone(),
        created_at: m.created_at,
        edited_at: m.edited_at,
        is_system: m.kind.as_deref() == Some("system"),
        embeds: crate::embed::embeds_from_wire(&m.embeds),
    })
}

fn channel_from_wire(c: &ChannelWire) -> Option<Channel> {
    let kind = match c.kind.as_str() {
        "text" => ChannelKind::Text,
        "voice" => ChannelKind::Voice,
        _ => return None, // type futur inconnu : ignoré
    };
    Some(Channel {
        id: sf(&c.id)?,
        space_id: sf(&c.space_id)?,
        name: c.name.clone(),
        kind,
        position: c.position,
        permissions: c
            .my_permissions
            .as_deref()
            .and_then(PermissionBits::parse)
            .map(PermissionBits::bits),
        voice_access_only: c.voice_access_only.unwrap_or(false),
    })
}

fn counts(map: &BTreeMap<String, u32>) -> Vec<(Snowflake, u32)> {
    map.iter().filter_map(|(k, v)| Some((sf(k)?, *v))).collect()
}

impl Stores {
    pub fn new() -> Self {
        Self::default()
    }

    /// Le `ready` est un snapshot : espaces, canaux et non-lus sont remplacés.
    /// Les messages déjà chargés sont conservés. Éléments invalides ignorés ;
    /// retourne leur nombre.
    pub fn ingest_ready(&self, ready: &Ready) -> usize {
        let mut skipped = 0;
        self.spaces.clear();
        self.channels.clear();
        self.categories.clear();
        for v in &ready.spaces {
            match serde_json::from_value::<SpaceWire>(v.clone()) {
                Ok(w) => skipped += self.ingest_space(&w),
                Err(_) => skipped += 1,
            }
        }
        let unread = ready
            .extra
            .get("unreadCounts")
            .and_then(|v| serde_json::from_value::<BTreeMap<String, u32>>(v.clone()).ok())
            .unwrap_or_default();
        self.unread.replace(counts(&unread));
        self.social.set_me(sf(&ready.user.id));
        // Le `ready` ne donne que le statut de l'utilisateur ; le reste arrive par `presence_update`.
        self.presence.clear();
        if let (Some(me), Some(st)) = (sf(&ready.user.id), UserStatus::parse(&ready.user.status)) {
            self.presence.set(me, st);
        }
        self.dms.replace_all(
            ready
                .dm_channels
                .iter()
                .filter_map(crate::dm::dm_channel_from_value),
        );
        self.ingest_ready_voice(ready);
        let _ = self.ingest_ready_layout(ready);
        self.ingest_ready_calls(ready);
        skipped
    }

    /// Ajoute ou met à jour un espace et ses canaux (`ready`, rejoindre un espace).
    /// Retourne le nombre d'éléments ignorés (identifiant invalide, type de canal inconnu).
    pub fn ingest_space(&self, w: &SpaceWire) -> usize {
        let (Some(id), Some(owner_id)) = (sf(&w.id), sf(&w.owner_id)) else {
            return 1;
        };
        self.spaces.upsert(Space {
            id,
            name: w.name.clone(),
            owner_id,
            created_at: w.created_at,
        });
        let mut skipped = 0;
        for c in &w.channels {
            match channel_from_wire(c) {
                Some(c) => self.channels.upsert(c),
                None => skipped += 1,
            }
        }
        let cats = w
            .categories
            .iter()
            .filter_map(|c| {
                Some(crate::category::Category {
                    id: sf(&c.id)?,
                    space_id: id,
                    name: c.name.clone(),
                    position: c.position,
                })
            })
            .collect();
        self.categories.replace_space(
            id,
            cats,
            w.channels
                .iter()
                .filter_map(|c| Some((sf(&c.id)?, c.category_id.as_deref().and_then(sf)))),
        );
        skipped
    }

    /// Lève une alerte si le message en mérite une : pas de soi-même, niveau du canal (DM :
    /// toujours), mention directe, puis passerelle Ne pas déranger.
    fn raise_alert(&self, m: &Message, is_dm: bool) {
        use crate::notify::{
            is_alert_allowed, is_message_alert, mentions_user, Alert, AlertKind, ChannelPolicy,
            MessageAlertInput, MessageMentions,
        };
        let Some(me) = self.social.me() else { return };
        let policy = if is_dm {
            ChannelPolicy::default()
        } else {
            let Some(ch) = self.channels.get(m.channel_id) else {
                return;
            };
            let now = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .map_or(0, |d| d.as_millis() as i64);
            self.notifications.policy(ch.space_id, ch.id, now)
        };
        let content = m.content.as_deref().unwrap_or_default();
        let input = MessageAlertInput {
            authored_by_self: m.user_id == me,
            is_dm,
            all_channels: false,
            policy,
            mentions: MessageMentions {
                direct: mentions_user(content, &me.to_string()),
                ..Default::default()
            },
        };
        let status = self.presence.status(me);
        if is_message_alert(&input) && is_alert_allowed(AlertKind::Message, Some(status)) {
            self.alerts.push(Alert {
                conversation: m.channel_id,
                is_dm,
                message: m.id,
                author: m.user_id,
                preview: content.chars().take(80).collect(),
            });
        }
    }

    /// `spaceLayout` / `folders` / `layoutUpdatedAt` du ready, en LWW (jamais effacés par un
    /// ready : un ready plus ancien rend `Stale`, l'appelant repousse le layout local vers
    /// cette instance). `None` si le ready ne porte pas de disposition (`spaceLayout: null`).
    pub fn ingest_ready_layout(&self, ready: &Ready) -> Option<crate::layout::LwwOutcome> {
        let items = serde_json::from_value(ready.extra.get("spaceLayout")?.clone()).ok()?;
        let folders = ready
            .extra
            .get("folders")
            .and_then(|v| serde_json::from_value(v.clone()).ok())
            .unwrap_or_default();
        let ts = ready.extra.get("layoutUpdatedAt").and_then(|v| v.as_i64());
        Some(self.layout.apply(items, folders, ts))
    }
    fn ingest_ready_voice(&self, ready: &Ready) {
        let get = |k: &str| ready.extra.get(k).cloned().unwrap_or_default();
        self.voice.replace_all(
            &serde_json::from_value(get("voiceStates")).unwrap_or_default(),
            &serde_json::from_value(get("voiceUserStates")).unwrap_or_default(),
            &serde_json::from_value(get("spaceVoiceStates")).unwrap_or_default(),
        );
    }

    /// `ready.activeCalls` : les appels en cours remplacent l'état local.
    fn ingest_ready_calls(&self, ready: &Ready) {
        self.dm_calls.clear();
        let me = sf(&ready.user.id);
        let Some(arr) = ready.extra.get("activeCalls").and_then(|v| v.as_array()) else {
            return;
        };
        for c in arr {
            let text = |k: &str| c.get(k).and_then(|v| v.as_str()).map(str::to_owned);
            let (dm_id, federated_id) = (
                text("dmChannelId").and_then(|d| sf(&d)),
                text("federatedCallId"),
            );
            let Some(caller_id) = text("callerId").and_then(|d| sf(&d)) else {
                continue;
            };
            if dm_id.is_none() && federated_id.is_none() {
                continue;
            }
            self.dm_calls.upsert(DmCall {
                dm_id,
                federated_id,
                caller_id,
                caller_name: String::new(),
                state: if text("state").as_deref() == Some("active") {
                    CallState::Active
                } else {
                    CallState::Ringing
                },
                outgoing: Some(caller_id) == me,
            });
        }
    }

    /// Applique un événement ; `true` si un store a changé.
    pub fn apply_event(&self, ev: &ServerEvent) -> bool {
        match ev {
            ServerEvent::MessageCreated(m) | ServerEvent::MessageUpdated(m) => {
                match message_from_wire(m) {
                    Some(msg) => {
                        if matches!(ev, ServerEvent::MessageCreated(_))
                            && !self.messages.contains(msg.id)
                        {
                            self.raise_alert(&msg, false);
                        }
                        self.messages.upsert(msg);
                        true
                    }
                    None => false,
                }
            }
            ServerEvent::MessageDeleted {
                message_id,
                channel_id,
            } => {
                match (sf(message_id), sf(channel_id)) {
                    // Ne supprime que si le message appartient bien à ce canal.
                    (Some(m), Some(c))
                        if self.messages.get(m).is_some_and(|x| x.channel_id == c) =>
                    {
                        self.messages.remove(m).is_some()
                    }
                    _ => false,
                }
            }
            ServerEvent::DmMessageCreated(w) | ServerEvent::DmMessageUpdated(w) => {
                match crate::dm::dm_message_from_wire(w) {
                    Some(msg) => {
                        if matches!(ev, ServerEvent::DmMessageCreated(_)) {
                            self.dms.touch(msg.channel_id, msg.created_at);
                            if !self.messages.contains(msg.id) {
                                self.raise_alert(&msg, true);
                            }
                        }
                        self.messages.upsert(msg);
                        true
                    }
                    None => false,
                }
            }
            ServerEvent::DmMessageDeleted {
                message_id,
                dm_channel_id,
            } => match (sf(message_id), sf(dm_channel_id)) {
                (Some(m), Some(c)) if self.messages.get(m).is_some_and(|x| x.channel_id == c) => {
                    self.messages.remove(m).is_some()
                }
                _ => false,
            },
            ServerEvent::DmChannelCreated(w) => match crate::dm::dm_channel_from_wire(w) {
                Some(d) => {
                    self.dms.upsert(d);
                    true
                }
                None => false,
            },
            ServerEvent::DmChannelClosed { dm_channel_id } => {
                sf(dm_channel_id).is_some_and(|d| self.dms.remove(d))
            }
            ServerEvent::ChannelUnreadCount(c) => {
                self.unread.merge(counts(c));
                true
            }
            ServerEvent::ChannelAck { channel_id, .. } => match sf(channel_id) {
                Some(c) => {
                    self.unread.clear_channel(c);
                    true
                }
                None => false,
            },
            ServerEvent::VoiceStateUpdate {
                channel_id,
                user_id,
                action,
                ..
            } => match (sf(channel_id), sf(user_id)) {
                (Some(c), Some(u)) => match action {
                    VoiceAction::Join => {
                        self.voice.join(u, c);
                        true
                    }
                    VoiceAction::Leave => self.voice.leave(u, c),
                },
                _ => false,
            },
            ServerEvent::VoiceStatusUpdate {
                user_id,
                channel_id,
                flags,
            } => match (sf(user_id), sf(channel_id)) {
                (Some(u), Some(c)) => {
                    self.voice.set_flags(u, c, *flags);
                    true
                }
                _ => false,
            },
            ServerEvent::VoiceSpaceMuted {
                user_id,
                space_id,
                muted,
                ..
            } => self.restrict(space_id, user_id, |r| r.space_muted = *muted),
            ServerEvent::VoiceSpaceDeafened {
                user_id,
                space_id,
                deafened,
                ..
            } => self.restrict(space_id, user_id, |r| r.space_deafened = *deafened),
            ServerEvent::VoicePermissionMuted {
                user_id,
                space_id,
                muted,
            } => self.restrict(space_id, user_id, |r| r.permission_muted = *muted),
            ServerEvent::VoiceMoved {
                user_id,
                new_channel_id,
                ..
            } => match (sf(user_id), sf(new_channel_id)) {
                (Some(u), Some(c)) => {
                    self.voice.join(u, c);
                    true
                }
                _ => false,
            },
            ServerEvent::VoiceDisconnected {
                user_id,
                channel_id,
                ..
            } => match (sf(user_id), sf(channel_id)) {
                (Some(u), Some(c)) => self.voice.leave(u, c),
                _ => false,
            },
            ServerEvent::DmCallIncoming {
                dm_channel_id,
                federated_call_id,
                caller_id,
                caller_name,
                ..
            } => match sf(caller_id) {
                Some(caller_id) => {
                    let dm_id = dm_channel_id.as_deref().and_then(sf);
                    if dm_id.is_none() && federated_call_id.is_none() {
                        return false;
                    }
                    self.dm_calls.upsert(DmCall {
                        dm_id,
                        federated_id: federated_call_id.clone(),
                        caller_id,
                        caller_name: caller_name.clone(),
                        state: CallState::Ringing,
                        outgoing: false,
                    });
                    true
                }
                None => false,
            },
            ServerEvent::DmCallAccepted {
                dm_channel_id,
                federated_call_id,
                ..
            } => self.dm_calls.activate(
                dm_channel_id.as_deref().and_then(sf),
                federated_call_id.as_deref(),
            ),
            ServerEvent::DmCallRejected {
                dm_channel_id,
                federated_call_id,
            }
            | ServerEvent::DmCallEnded {
                dm_channel_id,
                federated_call_id,
            } => self.dm_calls.remove(
                dm_channel_id.as_deref().and_then(sf),
                federated_call_id.as_deref(),
            ),
            ServerEvent::DmCallUndeliverable {
                dm_channel_id,
                federated_call_id,
                terminal: true,
                ..
            } => self.dm_calls.remove(
                dm_channel_id.as_deref().and_then(sf),
                Some(federated_call_id),
            ),
            // Refus serveur d'un `dm_call_start`/`dm_call_accept` : le client abandonne l'appel.
            ServerEvent::Error(e)
                if e.code.as_ref().is_some_and(|c| {
                    matches!(c.as_str(), "dm_call_in_progress" | "dm_call_not_found")
                }) =>
            {
                e.dm_channel_id
                    .as_deref()
                    .and_then(sf)
                    .is_some_and(|d| self.dm_calls.remove(Some(d), None))
            }
            ServerEvent::EmbedsResolved {
                message_id,
                channel_id,
                embeds,
            } => match (sf(message_id), sf(channel_id)) {
                (Some(m), Some(c)) => {
                    self.messages
                        .set_embeds(m, c, crate::embed::embeds_from_wire(embeds))
                }
                _ => false,
            },
            ServerEvent::SpaceLayoutUpdated {
                layout,
                folders,
                updated_at,
            } => {
                self.layout
                    .apply(layout.clone(), folders.clone(), *updated_at)
                    == crate::layout::LwwOutcome::Accepted
            }
            ServerEvent::FederationPeerActive { peer_origin } => self
                .federation
                .set_peer(peer_origin, crate::instances::PeerNotice::Active),
            ServerEvent::FederationPeerRejected {
                peer_origin,
                reason,
                reason_code,
                ..
            } => self.federation.set_peer(
                peer_origin,
                crate::instances::PeerNotice::Rejected {
                    reason: reason.clone(),
                    code: reason_code.clone(),
                },
            ),
            ServerEvent::FederationPeerResetDetected { origin } => self
                .federation
                .set_peer(origin, crate::instances::PeerNotice::ResetDetected),
            ServerEvent::FederationApprovalRequestReceived { .. }
            | ServerEvent::FederationPeersChanged => {
                self.federation.mark_approvals_stale();
                true
            }
            ServerEvent::PeeringSubscriptionChanged => {
                self.federation.mark_subscriptions_stale();
                true
            }
            ServerEvent::PeeringNotificationReceived { .. } => {
                self.federation.mark_notifications_stale();
                true
            }
            ServerEvent::NotificationSettingsUpdated(w) => self.notifications.apply(w),
            ServerEvent::PresenceUpdate {
                user_id, status, ..
            } => match (sf(user_id), UserStatus::parse(status)) {
                (Some(u), Some(st)) => self.presence.set(u, st),
                _ => false,
            },
            ServerEvent::FriendRequestReceived(r) | ServerEvent::FriendRequestSent(r) => {
                self.social.upsert_request(r)
            }
            ServerEvent::FriendRequestAccepted { friend, request_id } => {
                let removed = sf(request_id).is_some_and(|id| self.social.remove_request(id));
                match friend_from_wire(friend) {
                    Some(f) => {
                        self.social.upsert_friend(f);
                        true
                    }
                    None => removed,
                }
            }
            ServerEvent::FriendRequestDeclined { request_id, .. }
            | ServerEvent::FriendRequestCancelled { request_id, .. } => {
                sf(request_id).is_some_and(|id| self.social.remove_request(id))
            }
            ServerEvent::FriendRemoved { user_id } => {
                sf(user_id).is_some_and(|id| self.social.remove_friend(id))
            }
            ServerEvent::SpaceVoiceState {
                space_id,
                voice_states,
                user_states,
                space_flags,
            } => match sf(space_id) {
                Some(sp) => {
                    let chans: Vec<_> = self
                        .channels
                        .list_by_space(sp)
                        .into_iter()
                        .map(|c| c.id)
                        .collect();
                    self.voice
                        .replace_space(sp, &chans, voice_states, user_states, space_flags);
                    true
                }
                None => false,
            },
            _ => false,
        }
    }

    fn restrict(
        &self,
        space: &str,
        user: &str,
        f: impl FnOnce(&mut crate::voice::Restrictions),
    ) -> bool {
        match (sf(space), sf(user)) {
            (Some(s), Some(u)) => {
                self.voice.update_restrictions(s, u, f);
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn ready(v: serde_json::Value) -> Ready {
        let mut base = json!({"user":{"id":"7","username":"u","status":"online"},"dmChannels":[]});
        base.as_object_mut()
            .unwrap()
            .extend(v.as_object().unwrap().clone());
        serde_json::from_value(base).unwrap()
    }
    fn ev(j: serde_json::Value) -> ServerEvent {
        serde_json::from_value(j).unwrap()
    }
    fn sfn(n: u64) -> Snowflake {
        Snowflake::parse(&n.to_string()).unwrap()
    }

    #[test]
    fn ready_fills_spaces_channels_unread_and_skips_bad() {
        let st = Stores::new();
        let r = ready(json!({
            "spaces":[
              {"id":"1","name":"S","ownerId":"2","createdAt":5,"channels":[
                {"id":"10","spaceId":"1","name":"g","type":"text","position":1,"myPermissions":"1024"},
                {"id":"11","spaceId":"1","name":"v","type":"voice","myPermissions":"0","voiceAccessOnly":true},
                {"id":"12","spaceId":"1","name":"?","type":"stage"}]},
              {"name":"sans id"}],
            "unreadCounts":{"10":4}
        }));
        assert_eq!(st.ingest_ready(&r), 2); // type inconnu + espace invalide
        assert_eq!(st.spaces.list().len(), 1);
        let ch = st.channels.list_by_space(sfn(1));
        assert_eq!(ch.len(), 2);
        assert_eq!(st.channels.get(sfn(10)).unwrap().permissions, Some(1024));
        let moved_voice = st.channels.get(sfn(11)).unwrap();
        assert_eq!(moved_voice.permissions, Some(0));
        assert!(moved_voice.voice_access_only);
        assert!(crate::join_event(&st.channels, sfn(11)).is_ok());
        assert_eq!(st.unread.count(sfn(10)), 4);
    }

    #[test]
    fn second_ready_replaces_snapshot_but_keeps_messages() {
        let st = Stores::new();
        st.ingest_ready(&ready(
            json!({"spaces":[{"id":"1","name":"S","ownerId":"2","channels":[]}]}),
        ));
        st.apply_event(&ev(json!({"type":"message_created","message":{"id":"5","channelId":"10","userId":"7","content":"a"}})));
        st.ingest_ready(&ready(json!({"spaces":[]})));
        assert!(st.spaces.list().is_empty());
        assert!(st.messages.contains(sfn(5)));
    }

    #[test]
    fn message_lifecycle() {
        let st = Stores::new();
        let m = |content: &str| json!({"id":"5","channelId":"10","userId":"7","content":content,"createdAt":9});
        assert!(st.apply_event(&ev(json!({"type":"message_created","message":m("a")}))));
        assert!(!st.messages.get(sfn(5)).unwrap().is_system);
        assert!(st.apply_event(&ev(json!({"type":"message_updated","message":{"id":"5","channelId":"10","userId":"7","content":"b","editedAt":10}}))));
        let got = st.messages.get(sfn(5)).unwrap();
        assert_eq!(
            (got.content.as_deref(), got.edited_at),
            (Some("b"), Some(10))
        );
        assert_eq!(st.messages.list_by_channel(sfn(10)).len(), 1);
        // suppression avec un mauvais canal : ignorée
        assert!(!st.apply_event(&ev(
            json!({"type":"message_deleted","messageId":"5","channelId":"99"})
        )));
        assert!(st.apply_event(&ev(
            json!({"type":"message_deleted","messageId":"5","channelId":"10"})
        )));
        assert!(st.messages.list().is_empty());
        assert!(!st.apply_event(&ev(
            json!({"type":"message_deleted","messageId":"5","channelId":"10"})
        )));
    }

    #[test]
    fn system_message_is_flagged() {
        let st = Stores::new();
        st.apply_event(&ev(json!({"type":"message_created","message":{"id":"6","channelId":"10","userId":"7","content":"poke","type":"system"}})));
        assert!(st.messages.get(sfn(6)).unwrap().is_system);
    }

    #[test]
    fn invalid_ids_and_other_events_ignored() {
        let st = Stores::new();
        assert!(!st.apply_event(&ev(
            json!({"type":"message_created","message":{"id":"abc","channelId":"10","userId":"7"}})
        )));
        assert!(!st.apply_event(&ev(json!({"type":"typing","channelId":"1"}))));
        assert!(!st.apply_event(&ServerEvent::Pong));
    }

    #[test]
    fn unread_count_and_ack_events() {
        let st = Stores::new();
        st.apply_event(&ev(
            json!({"type":"channel_unread_count","counts":{"10":2,"11":1}}),
        ));
        assert_eq!(st.unread.count(sfn(10)), 2);
        st.apply_event(&ev(
            json!({"type":"channel_ack","channelId":"10","messageId":"5"}),
        ));
        assert!(!st.unread.is_unread(sfn(10)) && st.unread.is_unread(sfn(11)));
    }

    #[test]
    fn ready_fills_voice_state() {
        let st = Stores::new();
        st.ingest_ready(&ready(json!({
            "voiceStates":{"11":["7","8"]},
            "voiceUserStates":{"7":{"isMuted":true,"isDeafened":false,"isCameraOn":false,"isScreenSharing":false}},
            "spaceVoiceStates":{"1:8":{"spaceMuted":false,"spaceDeafened":true,"permissionMuted":false}}
        })));
        assert_eq!(st.voice.channel_users(sfn(11)).len(), 2);
        assert!(st.voice.get(sfn(7)).unwrap().muted);
        assert!(st.voice.restrictions(sfn(1), sfn(8)).space_deafened);
        // Un nouveau ready remplace l'état.
        st.ingest_ready(&ready(json!({})));
        assert!(st.voice.get(sfn(7)).is_none());
    }

    #[test]
    fn voice_events_drive_the_store() {
        let st = Stores::new();
        assert!(st.apply_event(&ev(
            json!({"type":"voice_state_update","channelId":"11","userId":"7","action":"join"})
        )));
        assert!(st.apply_event(&ev(json!({"type":"voice_status_update","userId":"7","channelId":"11","isMuted":true,"isDeafened":true,"isCameraOn":false,"isScreenSharing":false}))));
        let v = st.voice.get(sfn(7)).unwrap();
        assert!(v.muted && v.deafened);
        assert!(st.apply_event(&ev(json!({"type":"voice_space_muted","userId":"7","channelId":"11","spaceId":"1","muted":true}))));
        assert!(st.apply_event(&ev(json!({"type":"voice_space_deafened","userId":"7","channelId":"11","spaceId":"1","deafened":true}))));
        assert!(st.apply_event(&ev(
            json!({"type":"voice_permission_muted","userId":"7","spaceId":"1","muted":true})
        )));
        let r = st.voice.restrictions(sfn(1), sfn(7));
        assert!(r.space_muted && r.space_deafened && r.permission_muted);
        st.apply_event(&ev(json!({"type":"voice_space_muted","userId":"7","channelId":"11","spaceId":"1","muted":false})));
        assert!(!st.voice.restrictions(sfn(1), sfn(7)).space_muted);
        // Déplacement : leave ancien, join nouveau, voice_moved.
        st.apply_event(&ev(
            json!({"type":"voice_state_update","channelId":"11","userId":"7","action":"leave"}),
        ));
        st.apply_event(&ev(
            json!({"type":"voice_state_update","channelId":"12","userId":"7","action":"join"}),
        ));
        assert!(st.apply_event(&ev(
            json!({"type":"voice_moved","userId":"7","oldChannelId":"11","newChannelId":"12"})
        )));
        assert_eq!(st.voice.get(sfn(7)).unwrap().channel_id, sfn(12));
        // Déconnexion forcée.
        assert!(st.apply_event(&ev(
            json!({"type":"voice_disconnected","userId":"7","channelId":"12"})
        )));
        assert!(st.voice.get(sfn(7)).is_none());
        // Leave tardif / inconnu : aucun changement.
        assert!(!st.apply_event(&ev(
            json!({"type":"voice_state_update","channelId":"12","userId":"7","action":"leave"})
        )));
        assert!(!st.apply_event(&ev(
            json!({"type":"voice_state_update","channelId":"x","userId":"7","action":"join"})
        )));
    }

    #[test]
    fn space_voice_state_replaces_only_that_space() {
        let st = Stores::new();
        st.ingest_ready(&ready(json!({"spaces":[
            {"id":"1","name":"S","ownerId":"2","createdAt":5,"channels":[{"id":"11","spaceId":"1","name":"v","type":"voice"}]},
            {"id":"3","name":"T","ownerId":"2","createdAt":5,"channels":[{"id":"31","spaceId":"3","name":"v","type":"voice"}]}],
            "voiceStates":{"11":["7"],"31":["8"]}})));
        st.apply_event(&ev(json!({"type":"space_voice_state","spaceId":"1","voiceStates":{"11":["9"]},"voiceChannelElapsedSeconds":{},"voiceUserStates":{},"spaceVoiceStates":{}})));
        assert!(st.voice.get(sfn(7)).is_none());
        assert_eq!(st.voice.get(sfn(9)).unwrap().channel_id, sfn(11));
        assert_eq!(st.voice.get(sfn(8)).unwrap().channel_id, sfn(31));
    }

    #[test]
    fn dm_call_lifecycle_from_events() {
        let st = Stores::new();
        assert!(st.apply_event(&ev(
            json!({"type":"dm_call_incoming","dmChannelId":"3","callerId":"7","callerName":"alice"})
        )));
        let c = st.dm_calls.find(Some(sfn(3)), None).unwrap();
        assert_eq!(
            (c.state, c.outgoing, c.caller_name.as_str()),
            (CallState::Ringing, false, "alice")
        );
        assert!(st.apply_event(&ev(json!({"type":"dm_call_accepted","dmChannelId":"3"}))));
        assert_eq!(
            st.dm_calls.find(Some(sfn(3)), None).unwrap().state,
            CallState::Active
        );
        assert!(
            !st.apply_event(&ev(json!({"type":"dm_call_accepted","dmChannelId":"3"}))),
            "accept tardif : rien ne change"
        );
        assert!(st.apply_event(&ev(json!({"type":"dm_call_ended","dmChannelId":"3"}))));
        assert!(st.dm_calls.list().is_empty());
        assert!(!st.apply_event(&ev(json!({"type":"dm_call_ended","dmChannelId":"3"}))));
    }

    #[test]
    fn dm_call_rejected_and_federated_calls() {
        let st = Stores::new();
        st.apply_event(&ev(json!({"type":"dm_call_incoming","dmChannelId":null,"federatedCallId":"f1","callerId":"7","callerName":"a"})));
        assert!(st.dm_calls.find(None, Some("f1")).is_some());
        assert!(st.apply_event(&ev(
            json!({"type":"dm_call_rejected","dmChannelId":null,"federatedCallId":"f1"})
        )));
        assert!(st.dm_calls.list().is_empty());
        // Sans aucun identifiant exploitable : ignoré.
        assert!(!st.apply_event(&ev(
            json!({"type":"dm_call_incoming","dmChannelId":null,"callerId":"7","callerName":"a"})
        )));
    }

    #[test]
    fn dm_call_undeliverable_terminal_only_and_refusals_clear_outgoing() {
        let st = Stores::new();
        st.dm_calls.upsert(DmCall {
            dm_id: None,
            federated_id: Some("f1".into()),
            caller_id: sfn(7),
            caller_name: String::new(),
            state: CallState::Ringing,
            outgoing: true,
        });
        let undeliv = |terminal: bool| {
            ev(
                json!({"type":"dm_call_undeliverable","dmChannelId":null,"federatedCallId":"f1","terminal":terminal,"phase":"start","failures":[]}),
            )
        };
        assert!(!st.apply_event(&undeliv(false)));
        assert!(st.apply_event(&undeliv(true)));
        st.dm_calls.begin_outgoing(sfn(3), sfn(1), "moi");
        assert!(st.apply_event(&ev(
            json!({"type":"error","message":"x","code":"dm_call_in_progress","dmChannelId":"3"})
        )));
        assert!(st.dm_calls.list().is_empty());
        // Autre erreur : l'appel reste.
        st.dm_calls.begin_outgoing(sfn(3), sfn(1), "moi");
        assert!(!st.apply_event(&ev(
            json!({"type":"error","message":"x","code":"forbidden","dmChannelId":"3"})
        )));
        assert_eq!(st.dm_calls.list().len(), 1);
    }

    #[test]
    fn ready_active_calls_replace_state() {
        let st = Stores::new();
        st.dm_calls.begin_outgoing(sfn(99), sfn(1), "x");
        st.ingest_ready(&ready(json!({"activeCalls":[
            {"dmChannelId":"3","callerId":"7","participants":["7"],"startedAt":1,"state":"active"},
            {"dmChannelId":null,"federatedCallId":"f1","callerId":"8","participants":[],"startedAt":2,"state":"ringing"},
            {"dmChannelId":null,"callerId":"8","participants":[],"startedAt":2,"state":"ringing"}]})));
        assert_eq!(st.dm_calls.list().len(), 2);
        let c = st.dm_calls.find(Some(sfn(3)), None).unwrap();
        assert_eq!((c.state, c.outgoing), (CallState::Active, true)); // l'utilisateur du ready a l'id 7
        assert!(!st.dm_calls.find(None, Some("f1")).unwrap().outgoing);
    }

    #[test]
    fn friend_events_drive_the_social_store() {
        let st = Stores::new();
        st.ingest_ready(&ready(json!({}))); // utilisateur « 7 »
        let req = |id: &str, from: &str, to: &str| json!({"id":id,"fromId":from,"toId":to,"status":"pending","createdAt":5,"user":{"id":"2","username":"bob","status":"online"}});
        assert!(st.apply_event(&ev(
            json!({"type":"friend_request_received","request":req("20","2","7")})
        )));
        assert!(!st.social.request(sfn(20)).unwrap().outgoing);
        assert!(st.apply_event(&ev(
            json!({"type":"friend_request_sent","request":req("21","7","3")})
        )));
        assert!(st.social.request(sfn(21)).unwrap().outgoing);
        // Acceptée : la demande disparaît, l'ami apparaît.
        assert!(st.apply_event(&ev(json!({"type":"friend_request_accepted","requestId":"21","friend":{"id":"3","username":"carl","status":"online","addedAt":9}}))));
        assert!(st.social.request(sfn(21)).is_none() && st.social.is_friend(sfn(3)));
        // Annulée / refusée.
        assert!(st.apply_event(&ev(
            json!({"type":"friend_request_cancelled","requestId":"20","userId":"2"})
        )));
        assert!(
            !st.apply_event(&ev(
                json!({"type":"friend_request_declined","requestId":"20","userId":"2"})
            )),
            "déjà retirée"
        );
        // Retrait d'ami.
        assert!(st.apply_event(&ev(json!({"type":"friend_removed","userId":"3"}))));
        assert!(!st.apply_event(&ev(json!({"type":"friend_removed","userId":"3"}))));
        // Échec de relais : aucun état à changer.
        assert!(!st.apply_event(&ev(json!({"type":"friend_request_relay_failed","requestId":"1","reason":"peer_rejected","message":"m","targetHandle":"x@y"}))));
    }

    #[test]
    fn presence_from_ready_and_events() {
        let st = Stores::new();
        let mut r = ready(json!({}));
        r.user.status = "dnd".into();
        st.ingest_ready(&r);
        assert_eq!(st.presence.status(sfn(7)), UserStatus::Dnd);
        assert!(st.apply_event(&ev(
            json!({"type":"presence_update","userId":"2","status":"online"})
        )));
        assert!(
            !st.apply_event(&ev(
                json!({"type":"presence_update","userId":"2","status":"online"})
            )),
            "inchangé"
        );
        assert!(st.apply_event(&ev(
            json!({"type":"presence_update","userId":"2","status":"offline","activities":[]})
        )));
        assert_eq!(st.presence.status(sfn(2)), UserStatus::Offline);
        // Autre appareil : le statut de l'utilisateur lui-même change aussi.
        st.apply_event(&ev(
            json!({"type":"presence_update","userId":"7","status":"idle"}),
        ));
        assert_eq!(st.presence.status(sfn(7)), UserStatus::Idle);
        // Valeur inconnue / identifiant invalide : ignorés, sans erreur.
        assert!(!st.apply_event(&ev(
            json!({"type":"presence_update","userId":"2","status":"invisible"})
        )));
        assert!(!st.apply_event(&ev(
            json!({"type":"presence_update","userId":"x","status":"online"})
        )));
        // Un nouveau ready repart de zéro.
        st.apply_event(&ev(
            json!({"type":"presence_update","userId":"2","status":"idle"}),
        ));
        st.ingest_ready(&ready(json!({}))); // l'utilisateur du ready est « online »
        assert_eq!(st.presence.status(sfn(7)), UserStatus::Online);
        assert_eq!(st.presence.status(sfn(2)), UserStatus::Offline);
    }

    #[test]
    fn notification_settings_event_updates_store() {
        let st = Stores::new();
        let e = |lvl: &str, at: u32| {
            ev(
                json!({"type":"notification_settings_updated","setting":{"spaceId":"1","channelId":"10","level":lvl,"muted":false,"mutedUntil":null,"updatedAt":at}}),
            )
        };
        assert!(st.apply_event(&e("nothing", 5)));
        assert_eq!(
            st.notifications.policy(sfn(1), sfn(10), 0).level,
            bs_protocol::NotificationLevel::Nothing
        );
        assert!(!st.apply_event(&e("all", 4)), "plus ancien");
    }

    #[test]
    fn embeds_come_with_the_message_and_resolve_later() {
        let st = Stores::new();
        st.apply_event(&ev(json!({"type":"message_created","message":{"id":"5","channelId":"10","userId":"7","content":"https://x.org","embeds":[]}})));
        assert!(st.messages.get(sfn(5)).unwrap().embeds.is_empty());
        let resolved = json!({"type":"embeds_resolved","messageId":"5","channelId":"10","embeds":[{"url":"https://x.org","embedType":"generic","title":"X"},{"url":"javascript:1"}]});
        assert!(st.apply_event(&ev(resolved.clone())));
        let e = st.messages.get(sfn(5)).unwrap().embeds;
        assert_eq!(
            (e.len(), e[0].title.as_deref()),
            (1, Some("X")),
            "l'embed dangereux est ignoré"
        );
        assert!(!st.apply_event(&ev(resolved)), "inchangé");
        // Mauvais canal ou message inconnu : ignoré.
        assert!(!st.apply_event(&ev(
            json!({"type":"embeds_resolved","messageId":"5","channelId":"11","embeds":[]})
        )));
        assert!(!st.apply_event(&ev(
            json!({"type":"embeds_resolved","messageId":"99","channelId":"10","embeds":[]})
        )));
        // DM : pas de store de messages DM, rien à mettre à jour.
        assert!(!st.apply_event(&ev(
            json!({"type":"dm_embeds_resolved","messageId":"5","dmChannelId":"3","embeds":[]})
        )));
    }

    #[test]
    fn peering_events_mark_lists_stale() {
        let st = Stores::new();
        assert!(st.apply_event(&ev(json!({"type":"peering_subscription_changed"}))));
        assert_eq!(st.federation.stale(), (true, false));
        assert!(st.apply_event(&ev(
            json!({"type":"peering_notification_received","kind":"approved"})
        )));
        assert_eq!(st.federation.stale(), (true, true));
    }

    #[test]
    fn federation_peer_events_update_store() {
        let st = Stores::new();
        let o = "https://p.example";
        assert!(st.apply_event(&ev(json!({"type":"federation_peer_active","peerOrigin":o}))));
        assert!(!st.apply_event(&ev(json!({"type":"federation_peer_active","peerOrigin":o}))));
        assert!(st.apply_event(&ev(
            json!({"type":"federation_peer_reset_detected","origin":o})
        )));
        assert!(st.apply_event(&ev(json!({"type":"federation_peer_rejected","peerOrigin":o,"reason":"r","reasonCode":"auth_failures","affectedContexts":[]}))));
        assert_eq!(
            st.federation.peer(o),
            Some(crate::instances::PeerNotice::Rejected {
                reason: "r".into(),
                code: Some("auth_failures".into())
            })
        );
    }

    #[test]
    fn layout_from_ready_and_event_follow_lww() {
        let st = Stores::new();
        let r =
            ready(json!({"spaceLayout":[{"t":"s","id":"1"}],"folders":[],"layoutUpdatedAt":10}));
        assert_eq!(
            st.ingest_ready_layout(&r),
            Some(crate::layout::LwwOutcome::Accepted)
        );
        let old = ready(json!({"spaceLayout":[],"layoutUpdatedAt":3}));
        assert_eq!(
            st.ingest_ready_layout(&old),
            Some(crate::layout::LwwOutcome::Stale)
        );
        assert_eq!(st.layout.get().items.len(), 1);
        assert_eq!(
            st.ingest_ready_layout(&ready(json!({"spaceLayout":null}))),
            None
        );
        assert!(!st.apply_event(&ev(
            json!({"type":"space_layout_updated","layout":[],"folders":[],"updatedAt":9})
        )));
        assert!(st.apply_event(&ev(
            json!({"type":"space_layout_updated","layout":[],"folders":[],"updatedAt":11})
        )));
        assert!(st.layout.get().items.is_empty());
    }

    #[test]
    fn admin_events_mark_approvals_stale() {
        let st = Stores::new();
        assert!(!st.federation.approvals_stale());
        assert!(st.apply_event(&ev(json!({"type":"federation_peers_changed"}))));
        assert!(st.federation.approvals_stale());
    }

    #[test]
    fn dm_ready_and_events_feed_the_dm_store_and_messages() {
        let st = Stores::new();
        let ready: Ready = serde_json::from_value(json!({
            "user":{"id":"1","username":"moi","status":"online"},
            "dmChannels":[
                {"id":"3","createdAt":1,"members":[{"id":"2","username":"alice","status":"online"}]},
                {"id":"oops","members":[]}
            ]
        }))
        .unwrap();
        st.ingest_ready(&ready);
        assert_eq!(st.dms.list().len(), 1);
        assert!(
            st.apply_event(&ev(json!({"type":"dm_message_created","message":
            {"id":"9","dmChannelId":"3","userId":"2","content":"coucou","createdAt":500}})))
        );
        assert_eq!(st.messages.list_by_channel(sfn(3)).len(), 1);
        assert_eq!(st.dms.get(sfn(3)).unwrap().last_activity, 500);
        assert!(st.apply_event(&ev(json!({"type":"dm_message_updated","message":
            {"id":"9","dmChannelId":"3","userId":"2","content":"modifié","createdAt":500,"editedAt":600}}))));
        assert_eq!(
            st.messages.get(sfn(9)).unwrap().content.as_deref(),
            Some("modifié")
        );
        // Suppression : refusée si le DM annoncé n'est pas celui du message.
        assert!(!st.apply_event(&ev(
            json!({"type":"dm_message_deleted","messageId":"9","dmChannelId":"4"})
        )));
        assert!(st.apply_event(&ev(
            json!({"type":"dm_message_deleted","messageId":"9","dmChannelId":"3"})
        )));
        assert!(
            st.apply_event(&ev(json!({"type":"dm_channel_created","dmChannel":
            {"id":"5","createdAt":2,"members":[]}})))
        );
        assert!(st.dms.contains(sfn(5)));
        assert!(st.apply_event(&ev(json!({"type":"dm_channel_closed","dmChannelId":"5"}))));
        assert!(!st.dms.contains(sfn(5)));
    }

    fn alert_stores() -> Stores {
        let st = Stores::new();
        st.social.set_me(Some(sfn(1)));
        st.spaces.upsert(Space {
            id: sfn(5),
            name: "s".into(),
            owner_id: sfn(9),
            created_at: 0,
        });
        st.channels.upsert(Channel {
            id: sfn(10),
            space_id: sfn(5),
            name: "c".into(),
            kind: ChannelKind::Text,
            position: 0,
            permissions: None,
            voice_access_only: false,
        });
        st
    }
    fn chan_msg(id: u64, user: u64, content: &str) -> ServerEvent {
        ev(json!({"type":"message_created","message":
            {"id":id.to_string(),"channelId":"10","userId":user.to_string(),"content":content,"createdAt":1}}))
    }
    fn dm_msg(id: u64, user: u64, content: &str) -> ServerEvent {
        ev(json!({"type":"dm_message_created","message":
            {"id":id.to_string(),"dmChannelId":"3","userId":user.to_string(),"content":content,"createdAt":1}}))
    }

    #[test]
    fn dm_from_someone_else_raises_an_alert_but_not_my_own_or_a_replay() {
        let st = alert_stores();
        st.apply_event(&dm_msg(20, 2, "salut"));
        st.apply_event(&dm_msg(21, 1, "moi")); // soi-même
        st.apply_event(&dm_msg(20, 2, "salut")); // même événement rejoué
        let a = st.alerts.drain();
        assert_eq!(a.len(), 1);
        assert!(a[0].is_dm && a[0].conversation == sfn(3) && a[0].author == sfn(2));
        assert_eq!(a[0].preview, "salut");
        assert!(st.alerts.drain().is_empty(), "drain vide la file");
    }

    #[test]
    fn channel_alert_follows_the_level_and_mentions() {
        let st = alert_stores();
        // Niveau par défaut `mentions` : message ordinaire muet, mention directe alerte.
        st.apply_event(&chan_msg(30, 2, "bonjour"));
        assert!(st.alerts.drain().is_empty());
        st.apply_event(&chan_msg(31, 2, "hé <@1> !"));
        assert_eq!(st.alerts.drain().len(), 1);
        // `<@1>` dans un bloc de code ne compte pas ; une mention d'un autre non plus.
        st.apply_event(&chan_msg(32, 2, "`<@1>` et <@3>"));
        assert!(st.alerts.drain().is_empty());
        // Niveau `all` : tout alerte ; `nothing` : même une mention se tait.
        let set = |lvl: &str, at: u32| {
            st.apply_event(&ev(json!({"type":"notification_settings_updated","setting":
                {"spaceId":"5","channelId":"10","level":lvl,"muted":false,"mutedUntil":null,"updatedAt":at}})))
        };
        set("all", 1);
        st.apply_event(&chan_msg(33, 2, "bonjour"));
        assert_eq!(st.alerts.drain().len(), 1);
        set("nothing", 2);
        st.apply_event(&chan_msg(34, 2, "<@1>"));
        assert!(st.alerts.drain().is_empty());
    }

    #[test]
    fn do_not_disturb_holds_every_alert() {
        let st = alert_stores();
        st.presence.set(sfn(1), UserStatus::Dnd);
        st.apply_event(&dm_msg(40, 2, "urgent"));
        assert!(st.alerts.drain().is_empty());
        st.presence.set(sfn(1), UserStatus::Idle); // absent n'est pas DND
        st.apply_event(&dm_msg(41, 2, "ok"));
        assert_eq!(st.alerts.drain().len(), 1);
    }

    #[test]
    fn alert_queue_is_bounded_and_unknown_channel_is_ignored() {
        let st = alert_stores();
        for i in 0..60 {
            st.apply_event(&dm_msg(100 + i, 2, "x"));
        }
        let a = st.alerts.drain();
        assert_eq!(a.len(), 50);
        assert_eq!(a[0].message, sfn(110), "les plus anciennes sont écartées");
        st.apply_event(&ev(json!({"type":"message_created","message":
            {"id":"900","channelId":"77","userId":"2","content":"<@1>","createdAt":1}})));
        assert!(st.alerts.drain().is_empty());
    }

    #[test]
    fn ingest_space_adds_the_space_and_counts_skipped_items() {
        let st = Stores::new();
        let w: SpaceWire = serde_json::from_value(json!({"id":"5","name":"s","ownerId":"9",
            "channels":[{"id":"10","spaceId":"5","name":"g","type":"text","position":0},
                        {"id":"11","spaceId":"5","name":"f","type":"forum","position":1}]}))
        .unwrap();
        assert_eq!(st.ingest_space(&w), 1);
        assert!(st.spaces.contains(sfn(5)) && st.channels.get(sfn(10)).is_some());
        let bad: SpaceWire =
            serde_json::from_value(json!({"id":"x","name":"s","ownerId":"9"})).unwrap();
        assert_eq!(st.ingest_space(&bad), 1);
    }

    #[test]
    fn space_categories_and_channel_attachment_are_ingested() {
        let st = Stores::new();
        let w: SpaceWire = serde_json::from_value(json!({"id":"5","name":"s","ownerId":"9",
            "categories":[{"id":"70","name":"Général","position":0},{"id":"bad","name":"x"}],
            "channels":[{"id":"10","spaceId":"5","name":"a","type":"text","position":0,"categoryId":"70"},
                        {"id":"11","spaceId":"5","name":"b","type":"text","position":1,"categoryId":null}]}))
        .unwrap();
        assert_eq!(st.ingest_space(&w), 0);
        assert_eq!(st.categories.list_by_space(sfn(5)).len(), 1);
        assert_eq!(st.categories.category_of(sfn(10)), Some(sfn(70)));
        assert_eq!(st.categories.category_of(sfn(11)), None);
    }
}
