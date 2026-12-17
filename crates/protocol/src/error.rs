use serde::Deserialize;
use serde_json::Value;
use std::collections::BTreeMap;
#[derive(Clone, PartialEq, Eq, Hash, Debug, serde::Serialize, Deserialize)]
#[serde(transparent)]
pub struct ErrorCode(pub String);
impl ErrorCode {
    pub const UNAUTHORIZED: &'static str = "unauthorized";
    pub const FORBIDDEN: &'static str = "forbidden";
    pub const VALIDATION_FAILED: &'static str = "validation_failed";
    pub const RATE_LIMITED: &'static str = "rate_limited";
    pub const INVALID_CREDENTIALS: &'static str = "invalid_credentials";
    pub const ACCOUNT_DELETED: &'static str = "account_deleted";
    pub const USERNAME_TAKEN: &'static str = "username_taken";
    pub const REGISTRATION_CLOSED: &'static str = "registration_closed";
    pub const INVITE_REQUIRED: &'static str = "invite_required";
    pub const INVITE_INVALID: &'static str = "invite_invalid";
    pub const FEDERATED_REGISTRATION_CLOSED: &'static str = "federated_registration_closed";
    pub const HOME_INSTANCE_INVALID: &'static str = "home_instance_invalid";
    pub const PASSWORD_TOO_SHORT: &'static str = "password_too_short";
    pub const USERNAME_REQUIRED: &'static str = "username_required";
    pub const PASSWORD_REQUIRED: &'static str = "password_required";
    pub const MISSING_PERMISSION: &'static str = "missing_permission";
    pub const ROLE_HIERARCHY: &'static str = "role_hierarchy";
    pub const ALREADY_BANNED: &'static str = "already_banned";
    pub const BAN_NOT_FOUND: &'static str = "ban_not_found";
    pub const CANNOT_TARGET_OWNER: &'static str = "cannot_target_owner";
    pub const CANNOT_TARGET_SELF: &'static str = "cannot_target_self";
    pub const SPACE_OWNER_CANNOT_LEAVE: &'static str = "space_owner_cannot_leave";
    pub const MEMBER_NOT_FOUND: &'static str = "member_not_found";
    pub const USER_ID_REQUIRED: &'static str = "user_id_required";
    pub const VOICE_DISABLED: &'static str = "voice_disabled";
    pub const VOICE_CONNECT_FORBIDDEN: &'static str = "voice_connect_forbidden";
    pub const NOT_DM_MEMBER: &'static str = "not_dm_member";
    pub const CHANNEL_NOT_FOUND: &'static str = "channel_not_found";
    pub const DM_CALL_IN_PROGRESS: &'static str = "dm_call_in_progress";
    pub const DM_CALL_NOT_FOUND: &'static str = "dm_call_not_found";
    pub const CANNOT_FRIEND_SELF: &'static str = "cannot_friend_self";
    pub const USER_NOT_FOUND: &'static str = "user_not_found";
    pub const ALREADY_FRIENDS: &'static str = "already_friends";
    pub const FRIEND_REQUEST_PENDING: &'static str = "friend_request_pending";
    pub const FRIEND_REQUEST_NOT_FOUND: &'static str = "friend_request_not_found";
    pub const FRIEND_REQUEST_NOT_RECIPIENT: &'static str = "friend_request_not_recipient";
    pub const FRIEND_REQUEST_NOT_SENDER: &'static str = "friend_request_not_sender";
    pub const FRIEND_REQUEST_NOT_PENDING: &'static str = "friend_request_not_pending";
    pub const NOT_FRIENDS: &'static str = "not_friends";
    pub const INCOMING_REQUEST_EXISTS: &'static str = "incoming_request_exists";
    pub const PEER_REJECTED: &'static str = "peer_rejected";
    pub const PEER_UNREACHABLE: &'static str = "peer_unreachable";
    pub const MESSAGE_NOT_FOUND: &'static str = "message_not_found";
    pub const STATUS_INVALID: &'static str = "status_invalid";
    pub fn as_str(&self) -> &str {
        &self.0
    }
    pub fn is_known(&self) -> bool {
        [
            Self::UNAUTHORIZED,
            Self::FORBIDDEN,
            Self::VALIDATION_FAILED,
            Self::RATE_LIMITED,
            Self::INVALID_CREDENTIALS,
            Self::ACCOUNT_DELETED,
            Self::USERNAME_TAKEN,
            Self::REGISTRATION_CLOSED,
            Self::INVITE_REQUIRED,
            Self::INVITE_INVALID,
            Self::FEDERATED_REGISTRATION_CLOSED,
            Self::HOME_INSTANCE_INVALID,
            Self::PASSWORD_TOO_SHORT,
            Self::USERNAME_REQUIRED,
            Self::PASSWORD_REQUIRED,
            Self::MISSING_PERMISSION,
            Self::ROLE_HIERARCHY,
            Self::ALREADY_BANNED,
            Self::BAN_NOT_FOUND,
            Self::CANNOT_TARGET_OWNER,
            Self::CANNOT_TARGET_SELF,
            Self::SPACE_OWNER_CANNOT_LEAVE,
            Self::MEMBER_NOT_FOUND,
            Self::USER_ID_REQUIRED,
            Self::VOICE_DISABLED,
            Self::VOICE_CONNECT_FORBIDDEN,
            Self::NOT_DM_MEMBER,
            Self::CHANNEL_NOT_FOUND,
            Self::DM_CALL_IN_PROGRESS,
            Self::DM_CALL_NOT_FOUND,
            Self::MESSAGE_NOT_FOUND,
            Self::STATUS_INVALID,
            Self::CANNOT_FRIEND_SELF,
            Self::USER_NOT_FOUND,
            Self::ALREADY_FRIENDS,
            Self::FRIEND_REQUEST_PENDING,
            Self::FRIEND_REQUEST_NOT_FOUND,
            Self::FRIEND_REQUEST_NOT_RECIPIENT,
            Self::FRIEND_REQUEST_NOT_SENDER,
            Self::FRIEND_REQUEST_NOT_PENDING,
            Self::NOT_FRIENDS,
            Self::INCOMING_REQUEST_EXISTS,
            Self::PEER_REJECTED,
            Self::PEER_UNREACHABLE,
        ]
        .contains(&self.0.as_str())
    }
}
#[derive(Clone, Debug, Deserialize)]
pub struct ApiErrorBody {
    pub error: String,
    #[serde(default)]
    pub code: Option<ErrorCode>,
    #[serde(default, rename = "statusCode")]
    pub status_code: Option<u16>,
    #[serde(default)]
    pub details: Option<BTreeMap<String, Value>>,
    #[serde(default, rename = "retryAfter")]
    pub retry_after: Option<u64>,
}
impl ApiErrorBody {
    pub fn known_code(&self) -> Option<ErrorCode> {
        self.code.clone().filter(|x| x.is_known()).or_else(|| {
            let c = ErrorCode(self.error.clone());
            c.is_known().then_some(c)
        })
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn unknown_code() {
        let c: ErrorCode = serde_json::from_str("\"future\"").unwrap();
        assert!(!c.is_known())
    }
    #[test]
    fn retry_after() {
        let x: ApiErrorBody = serde_json::from_str(r#"{"error":"slow","retryAfter":7}"#).unwrap();
        assert_eq!(x.retry_after, Some(7))
    }
    #[test]
    fn code_fallback() {
        let x: ApiErrorBody =
            serde_json::from_str(r#"{"error":"forbidden","code":"future"}"#).unwrap();
        assert_eq!(x.known_code().unwrap().as_str(), "forbidden")
    }
    #[test]
    fn status() {
        let x: ApiErrorBody = serde_json::from_str(r#"{"error":"bad","statusCode":401}"#).unwrap();
        assert_eq!(x.status_code, Some(401))
    }
    #[test]
    fn moderation_codes_are_known() {
        for c in [
            "role_hierarchy",
            "already_banned",
            "ban_not_found",
            "space_owner_cannot_leave",
            "missing_permission",
            "voice_disabled",
            "voice_connect_forbidden",
            "not_dm_member",
            "channel_not_found",
            "dm_call_in_progress",
            "dm_call_not_found",
            "cannot_friend_self",
            "friend_request_pending",
            "incoming_request_exists",
            "not_friends",
            "message_not_found",
        ] {
            assert!(ErrorCode(c.into()).is_known(), "{c}");
        }
    }
}
