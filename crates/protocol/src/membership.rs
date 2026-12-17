//! DTO de membres et de bannissements. Sources : `packages/server/src/routes/spaces.ts`
//! (`GET/POST /api/spaces/:id/bans`, `DELETE …/bans/:uid`, `DELETE …/members/:uid`).
use crate::user::User;
use serde::{Deserialize, Serialize};

/// Entrée de `GET /api/spaces/:id/bans` (spaces.ts:1366-1377). `user` et `moderator`
/// valent `null` si le compte n'existe plus.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BanWire {
    pub space_id: String,
    pub user_id: String,
    #[serde(default)]
    pub reason: Option<String>,
    #[serde(default)]
    pub banned_by: Option<String>,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub user: Option<User>,
    #[serde(default)]
    pub moderator: Option<User>,
}

/// Corps de `POST /api/spaces/:id/bans` : `{ userId, reason? }` (spaces.ts:1386).
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BanRequest {
    pub user_id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub reason: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ban_request_shape() {
        let r = BanRequest {
            user_id: "8".into(),
            reason: None,
        };
        assert_eq!(serde_json::to_string(&r).unwrap(), r#"{"userId":"8"}"#);
        let r = BanRequest {
            user_id: "8".into(),
            reason: Some("spam".into()),
        };
        assert_eq!(
            serde_json::to_string(&r).unwrap(),
            r#"{"userId":"8","reason":"spam"}"#
        );
    }

    #[test]
    fn ban_entry_tolerates_deleted_accounts() {
        let b: BanWire = serde_json::from_str(
            r#"{"spaceId":"1","userId":"8","reason":null,"bannedBy":null,"createdAt":5,"user":null,"moderator":null}"#,
        )
        .unwrap();
        assert!(b.user.is_none() && b.moderator.is_none() && b.reason.is_none());
    }
}
