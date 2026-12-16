use crate::{secret::Secret, user::User};
use serde::{Deserialize, Serialize};
#[derive(Clone, Debug, Serialize)]
pub struct LoginRequest {
    pub username: String,
    pub password: Secret<String>,
}
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegisterRequest {
    pub username: String,
    pub password: Secret<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub display_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub avatar_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub home_instance: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub home_user_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub invite_token: Option<String>,
}
impl Default for RegisterRequest {
    fn default() -> Self {
        Self {
            username: String::new(),
            password: Secret::new(String::new()),
            display_name: None,
            avatar_color: None,
            home_instance: None,
            home_user_id: None,
            invite_token: None,
        }
    }
}
#[derive(Clone, Debug, Deserialize)]
pub struct AuthResponse {
    pub token: Secret<String>,
    pub user: User,
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn login_json() {
        let r = LoginRequest {
            username: "u".into(),
            password: Secret::new("p".into()),
        };
        assert_eq!(
            serde_json::to_string(&r).unwrap(),
            r#"{"username":"u","password":"p"}"#
        )
    }
    #[test]
    fn register_omits_none() {
        let r = RegisterRequest {
            username: "u".into(),
            password: Secret::new("p".into()),
            ..Default::default()
        };
        assert_eq!(
            serde_json::to_string(&r).unwrap(),
            r#"{"username":"u","password":"p"}"#
        )
    }
    #[test]
    fn response_parses() {
        let a: AuthResponse = serde_json::from_str(
            r#"{"token":"t","user":{"id":"1","username":"u","status":"offline"}}"#,
        )
        .unwrap();
        assert_eq!(a.token.expose(), "t")
    }
}
