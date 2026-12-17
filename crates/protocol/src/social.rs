//! DTO sociaux. Sources : `packages/shared/src/types.ts` (`Friend` :1048, `DiscoverUser` :1065,
//! `FriendRequest` :1086, `SendFriendRequest` :1106) et `packages/server/src/routes/{social,users}.ts`
//! (routes réelles : `/api/social/*` et `/api/users/:id/mutuals`).
use crate::user::User;
use serde::{Deserialize, Serialize};

/// `Friend` : profil + `addedAt`.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FriendWire {
    #[serde(flatten)]
    pub user: User,
    #[serde(default)]
    pub added_at: i64,
}

/// `FriendRequest` : `user` = l'autre partie (expéditeur si entrante, destinataire si sortante).
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct FriendRequestWire {
    pub id: String,
    pub from_id: String,
    pub to_id: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub user: Option<User>,
}

/// Corps de `POST /api/social/requests` : une identité fédérée (les deux champs ensemble) ou
/// un pseudo (`name` ou `name@domaine`). Construire via [`SendFriendRequest::username`] /
/// [`SendFriendRequest::identity`].
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SendFriendRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    username: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    home_user_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    home_instance: Option<String>,
}
impl SendFriendRequest {
    pub fn username(name: impl Into<String>) -> Self {
        Self {
            username: Some(name.into()),
            home_user_id: None,
            home_instance: None,
        }
    }
    /// L'identité prime côté serveur ; `username` est joint pour les serveurs qui l'ignorent.
    pub fn identity(
        home_user_id: impl Into<String>,
        home_instance: impl Into<String>,
        username: Option<String>,
    ) -> Self {
        Self {
            username,
            home_user_id: Some(home_user_id.into()),
            home_instance: Some(home_instance.into()),
        }
    }
}

/// Réponse de `POST /api/social/requests` : `{ success, requestId }`.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SendFriendResponse {
    pub request_id: String,
}

/// Corps de `PATCH /api/social/requests/:id`.
#[derive(Clone, Copy, Debug, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum FriendDecision {
    Accepted,
    Declined,
}
#[derive(Clone, Copy, Debug, Serialize)]
pub struct FriendDecisionBody {
    pub status: FriendDecision,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Relationship {
    #[default]
    None,
    Friends,
    OutboundPending,
    InboundPending,
}
impl<'de> Deserialize<'de> for Relationship {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Ok(match String::deserialize(d)?.as_str() {
            "friends" => Self::Friends,
            "outbound_pending" => Self::OutboundPending,
            "inbound_pending" => Self::InboundPending,
            _ => Self::None, // « none » et valeurs futures
        })
    }
}

/// `DiscoverUser`.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DiscoverUserWire {
    pub id: String,
    pub username: String,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub bio: Option<String>,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub home_instance: Option<String>,
    #[serde(default)]
    pub home_user_id: Option<String>,
    #[serde(default)]
    pub mutual_friend_count: u32,
    #[serde(default)]
    pub mutual_space_count: u32,
    #[serde(default)]
    pub relationship: Relationship,
    #[serde(default)]
    pub request_id: Option<String>,
}

/// Réponse de `GET /api/social/discover` : `{ users, total }`.
#[derive(Clone, Debug, Deserialize)]
pub struct DiscoverResponse {
    pub users: Vec<DiscoverUserWire>,
    #[serde(default)]
    pub total: u32,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MutualSpace {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub avatar_color: Option<serde_json::Value>,
}

/// Réponse de `GET /api/users/:id/mutuals`.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MutualsResponse {
    #[serde(default)]
    pub mutual_friends: Vec<User>,
    #[serde(default)]
    pub mutual_spaces: Vec<MutualSpace>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn friend_flattens_profile_and_added_at() {
        let f: FriendWire = serde_json::from_str(
            r#"{"id":"3","username":"bob","displayName":"Bob","status":"online","createdAt":1,"addedAt":99,"homeInstance":null}"#,
        )
        .unwrap();
        assert_eq!(
            (
                f.user.id.as_str(),
                f.user.display_name.as_deref(),
                f.added_at
            ),
            ("3", Some("Bob"), 99)
        );
    }
    #[test]
    fn request_with_and_without_user() {
        let r: FriendRequestWire = serde_json::from_str(
            r#"{"id":"9","fromId":"1","toId":"2","status":"pending","createdAt":5,"user":{"id":"1","username":"a","status":"offline"}}"#,
        )
        .unwrap();
        assert_eq!(
            (r.from_id.as_str(), r.user.unwrap().username.as_str()),
            ("1", "a")
        );
        assert!(
            serde_json::from_str::<FriendRequestWire>(r#"{"id":"9","fromId":"1","toId":"2"}"#)
                .unwrap()
                .user
                .is_none()
        );
    }
    #[test]
    fn send_bodies() {
        let j = |b: SendFriendRequest| serde_json::to_string(&b).unwrap();
        assert_eq!(
            j(SendFriendRequest::username("bob@x.org")),
            r#"{"username":"bob@x.org"}"#
        );
        assert_eq!(
            j(SendFriendRequest::identity(
                "h1",
                "x.org",
                Some("bob".into())
            )),
            r#"{"username":"bob","homeUserId":"h1","homeInstance":"x.org"}"#
        );
        assert_eq!(
            j(SendFriendRequest::identity("h1", "x.org", None)),
            r#"{"homeUserId":"h1","homeInstance":"x.org"}"#
        );
    }
    #[test]
    fn decision_body() {
        let b = |s| serde_json::to_string(&FriendDecisionBody { status: s }).unwrap();
        assert_eq!(b(FriendDecision::Accepted), r#"{"status":"accepted"}"#);
        assert_eq!(b(FriendDecision::Declined), r#"{"status":"declined"}"#);
    }
    #[test]
    fn discover_parses_relationship_and_tolerates_unknown() {
        let d: DiscoverResponse = serde_json::from_str(
            r#"{"users":[
              {"id":"1","username":"a","mutualFriendCount":2,"mutualSpaceCount":1,"relationship":"outbound_pending","requestId":"7"},
              {"id":"2","username":"b","relationship":"none"},
              {"id":"3","username":"c","relationship":"future"}],"total":3}"#,
        )
        .unwrap();
        assert_eq!(d.total, 3);
        assert_eq!(d.users[0].relationship, Relationship::OutboundPending);
        assert_eq!(
            (
                d.users[0].mutual_friend_count,
                d.users[0].request_id.as_deref()
            ),
            (2, Some("7"))
        );
        assert_eq!(d.users[2].relationship, Relationship::None);
    }
    #[test]
    fn mutuals_parse() {
        let m: MutualsResponse = serde_json::from_str(
            r#"{"mutualFriends":[{"id":"4","username":"d","status":"idle"}],"mutualSpaces":[{"id":"1","name":"S","icon":null,"avatarColor":"blue"}]}"#,
        )
        .unwrap();
        assert_eq!(
            (m.mutual_friends.len(), m.mutual_spaces[0].name.as_str()),
            (1, "S")
        );
    }
}
