use serde::Deserialize;
#[derive(Clone, Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct ReplicatedInstance {
    pub origin: String,
    pub username: String,
    #[serde(default)]
    pub domain: Option<String>,
}
#[derive(Clone, Debug, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct User {
    pub id: String,
    pub username: String,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub banner: Option<String>,
    #[serde(default)]
    pub accent_color: Option<String>,
    #[serde(default)]
    pub avatar_color: Option<String>,
    #[serde(default)]
    pub bio: Option<String>,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub custom_status: Option<String>,
    #[serde(default)]
    pub is_admin: bool,
    #[serde(default)]
    pub is_deleted: Option<bool>,
    #[serde(default)]
    pub discoverable: Option<bool>,
    #[serde(default)]
    pub profile_updated_at: Option<i64>,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub home_instance: Option<String>,
    #[serde(default)]
    pub home_user_id: Option<String>,
    #[serde(default)]
    pub replicated_instances: Vec<ReplicatedInstance>,
    #[serde(default)]
    pub show_activity: Option<bool>,
    #[serde(default)]
    pub federation_home_orphaned: Option<bool>,
    #[serde(default)]
    pub detached_home_instance: Option<String>,
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn minimum_user_defaults_created() {
        let u: User = serde_json::from_str(
            r#"{"id":"1","username":"sam","status":"offline","unknown":true}"#,
        )
        .unwrap();
        assert_eq!(u.created_at, 0);
        assert_eq!(u.username, "sam")
    }
    #[test]
    fn camel_case_profile_fields() {
        let u: User = serde_json::from_str(
            r#"{"id":"1","username":"a","status":"online","displayName":"A","createdAt":42}"#,
        )
        .unwrap();
        assert_eq!(u.display_name.as_deref(), Some("A"));
        assert_eq!(u.created_at, 42)
    }
}
