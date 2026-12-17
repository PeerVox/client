//! Alimentation des stores depuis `ready` et les événements WS.
use crate::{
    Channel, ChannelKind, ChannelStore, Message, MessageStore, Space, SpaceStore, UnreadStore,
};
use bs_protocol::{
    ChannelWire, MessageWithUser, PermissionBits, Ready, ServerEvent, Snowflake, SpaceWire,
};
use std::collections::BTreeMap;

/// Tous les stores de chat, partageables (clones = même état).
#[derive(Clone, Default)]
pub struct Stores {
    pub spaces: SpaceStore,
    pub channels: ChannelStore,
    pub messages: MessageStore,
    pub unread: UnreadStore,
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
        skipped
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
}
