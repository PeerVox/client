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
}
