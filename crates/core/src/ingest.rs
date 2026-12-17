//! Alimentation des stores depuis `ready` et les événements WS.
use crate::{
    Channel, ChannelKind, ChannelStore, Message, MessageStore, Space, SpaceStore, UnreadStore,
    VoiceStore,
};
use bs_protocol::{
    ChannelWire, MessageWithUser, PermissionBits, Ready, ServerEvent, Snowflake, SpaceWire,
    VoiceAction,
};
use std::collections::BTreeMap;

/// Tous les stores de chat, partageables (clones = même état).
#[derive(Clone, Default)]
pub struct Stores {
    pub spaces: SpaceStore,
    pub channels: ChannelStore,
    pub messages: MessageStore,
    pub unread: UnreadStore,
    pub voice: VoiceStore,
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
        for v in &ready.spaces {
            let Ok(w) = serde_json::from_value::<SpaceWire>(v.clone()) else {
                skipped += 1;
                continue;
            };
            let (Some(id), Some(owner_id)) = (sf(&w.id), sf(&w.owner_id)) else {
                skipped += 1;
                continue;
            };
            self.spaces.upsert(Space {
                id,
                name: w.name,
                owner_id,
                created_at: w.created_at,
            });
            for c in &w.channels {
                match channel_from_wire(c) {
                    Some(c) => self.channels.upsert(c),
                    None => skipped += 1,
                }
            }
        }
        let unread = ready
            .extra
            .get("unreadCounts")
            .and_then(|v| serde_json::from_value::<BTreeMap<String, u32>>(v.clone()).ok())
            .unwrap_or_default();
        self.unread.replace(counts(&unread));
        self.ingest_ready_voice(ready);
        skipped
    }

    fn ingest_ready_voice(&self, ready: &Ready) {
        let get = |k: &str| ready.extra.get(k).cloned().unwrap_or_default();
        self.voice.replace_all(
            &serde_json::from_value(get("voiceStates")).unwrap_or_default(),
            &serde_json::from_value(get("voiceUserStates")).unwrap_or_default(),
            &serde_json::from_value(get("spaceVoiceStates")).unwrap_or_default(),
        );
    }

    /// Applique un événement ; `true` si un store a changé.
    pub fn apply_event(&self, ev: &ServerEvent) -> bool {
        match ev {
            ServerEvent::MessageCreated(m) | ServerEvent::MessageUpdated(m) => {
                match message_from_wire(m) {
                    Some(msg) => {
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
                {"id":"11","spaceId":"1","name":"v","type":"voice"},
                {"id":"12","spaceId":"1","name":"?","type":"stage"}]},
              {"name":"sans id"}],
            "unreadCounts":{"10":4}
        }));
        assert_eq!(st.ingest_ready(&r), 2); // type inconnu + espace invalide
        assert_eq!(st.spaces.list().len(), 1);
        let ch = st.channels.list_by_space(sfn(1));
        assert_eq!(ch.len(), 2);
        assert_eq!(st.channels.get(sfn(10)).unwrap().permissions, Some(1024));
        assert_eq!(st.channels.get(sfn(11)).unwrap().permissions, None); // absent : inconnu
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
}
