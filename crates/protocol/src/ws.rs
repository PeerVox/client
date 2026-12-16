use crate::{error::ErrorCode, secret::Secret, user::User};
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
            _ => Ok(Self::Unknown),
        }
    }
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
}
