use crate::{
    chat::{MessageWithUser, ReactionWire},
    error::ErrorCode,
    secret::Secret,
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
            _ => Ok(Self::Unknown),
        }
    }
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
}
