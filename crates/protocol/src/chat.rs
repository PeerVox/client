//! DTO de chat minimaux (M1). Sources : `packages/shared/src/types.ts`.
use crate::user::User;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// `Channel` (types.ts:301-313) ; `type` = `'text' | 'voice'` (types.ts:282).
#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChannelWire {
    pub id: String,
    pub space_id: String,
    pub name: String,
    /// Valeur brute (`text`, `voice`) : tolère un futur type inconnu.
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub position: i32,
    /// `myPermissions` : chaîne décimale (BigInt côté serveur).
    #[serde(default)]
    pub my_permissions: Option<String>,
    /// Accès voix temporaire après déplacement par un modérateur.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub voice_access_only: Option<bool>,
    /// `categoryId` : catégorie d'affichage (`null` : hors catégorie).
    #[serde(default)]
    pub category_id: Option<String>,
}

/// Réponse de `GET /api/channels/:id/viewers`.
#[derive(Clone, Debug, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct ChannelViewersResponse {
    pub channel_id: String,
    pub user_ids: Vec<String>,
}

/// `ChannelCategory` (types.ts:284) : regroupement de canaux dans la barre latérale.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CategoryWire {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub position: i32,
}

/// `SpaceWithChannelsAndMembers` (types.ts:228-234) réduit à ce que M1 lit :
/// `Space` (types.ts:126-144) + `channels`. Les autres champs sont ignorés.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceWire {
    pub id: String,
    pub name: String,
    pub owner_id: String,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub channels: Vec<ChannelWire>,
    /// Catégories de canaux (`GET /api/spaces/:id`, `ready`).
    #[serde(default)]
    pub categories: Vec<CategoryWire>,
    /// Rôles (`GET /api/spaces/:id` et `ready`) ; `permissions` absent sans `MANAGE_ROLES`.
    #[serde(default)]
    pub roles: Vec<crate::role::RoleWire>,
}

/// `MessageWithUser` (types.ts:470-497) : `Message` + `user`. Pièces jointes,
/// embeds et réactions ne sont pas lus en M1.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageWithUser {
    pub id: String,
    pub channel_id: String,
    pub user_id: String,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub edited_at: Option<i64>,
    /// `type?: 'user' | 'system'` (types.ts:476) ; absent = message utilisateur.
    #[serde(rename = "type", default)]
    pub kind: Option<String>,
    #[serde(default)]
    pub user: Option<User>,
    #[serde(default)]
    pub attachments: Vec<crate::attachment::AttachmentWire>,
    /// Embeds déjà résolus ; les suivants arrivent par `embeds_resolved`.
    #[serde(default)]
    pub embeds: Vec<crate::embed::EmbedWire>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `CreateMessageRequest` (types.ts:922-926), `content` seul en M1.
#[derive(Clone, Debug, Serialize)]
pub struct CreateMessageRequest {
    /// Peut être vide si `attachments` ne l'est pas (`message_empty` sinon, messages.ts:348).
    pub content: String,
    /// Identifiants d'attachments téléversés (`AttachmentWire::id`).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<String>,
}

/// `Reaction` (types.ts:501-508).
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReactionWire {
    pub id: String,
    pub message_id: String,
    pub user_id: String,
    pub emoji: String,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub user: Option<User>,
}

/// `UpdateMessageRequest` (types.ts:928-930).
#[derive(Clone, Debug, Serialize)]
pub struct UpdateMessageRequest {
    pub content: String,
}

/// `ReadState` (types.ts:315-318).
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadState {
    pub channel_id: String,
    pub last_read_message_id: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn space_with_channels_ignores_unknown_fields() {
        let s: SpaceWire = serde_json::from_str(
            r#"{"id":"1","name":"S","ownerId":"2","createdAt":5,"icon":null,
                "members":[],"roles":[],"categories":[],
                "channels":[{"id":"10","spaceId":"1","name":"g","type":"text","position":2,
                             "topic":null,"myPermissions":"1024"}]}"#,
        )
        .unwrap();
        assert_eq!(s.channels[0].kind, "text");
        assert_eq!(s.channels[0].my_permissions.as_deref(), Some("1024"));
        assert_eq!(s.channels[0].voice_access_only, None);
        let moved: ChannelWire = serde_json::from_str(
            r#"{"id":"11","spaceId":"1","name":"voice","type":"voice","voiceAccessOnly":true}"#,
        )
        .unwrap();
        assert_eq!(moved.voice_access_only, Some(true));
        let wire = serde_json::to_value(moved).unwrap();
        assert_eq!(wire["voiceAccessOnly"], true);
    }

    #[test]
    fn message_with_user_minimal_and_full() {
        let m: MessageWithUser = serde_json::from_str(
            r#"{"id":"5","channelId":"10","userId":"7","replyToId":null,"content":"hi",
                "editedAt":null,"createdAt":1700,"attachments":[],"user":{"id":"7","username":"u","status":"online"}}"#,
        )
        .unwrap();
        assert_eq!(m.content.as_deref(), Some("hi"));
        assert_eq!(m.user.unwrap().username, "u");
        let m: MessageWithUser = serde_json::from_str(
            r#"{"id":"5","channelId":"10","userId":"7","content":null,"type":"system"}"#,
        )
        .unwrap();
        assert_eq!(m.kind.as_deref(), Some("system"));
        let m: MessageWithUser =
            serde_json::from_str(r#"{"id":"5","channelId":"10","userId":"7","content":null}"#)
                .unwrap();
        assert!(m.content.is_none() && m.edited_at.is_none());
    }

    #[test]
    fn channel_viewers_uses_camel_case_ids() {
        let response: ChannelViewersResponse =
            serde_json::from_str(r#"{"channelId":"10","userIds":["1","8"]}"#).unwrap();
        assert_eq!(response.channel_id, "10");
        assert_eq!(response.user_ids, ["1", "8"]);
        assert_eq!(
            serde_json::to_value(response).unwrap(),
            serde_json::json!({"channelId":"10","userIds":["1","8"]})
        );
    }

    #[test]
    fn create_request_shape() {
        let j = serde_json::to_string(&CreateMessageRequest {
            content: "x".into(),
            attachments: vec![],
        })
        .unwrap();
        assert_eq!(j, r#"{"content":"x"}"#);
        let j = serde_json::to_string(&CreateMessageRequest {
            content: String::new(),
            attachments: vec!["9".into()],
        })
        .unwrap();
        assert_eq!(j, r#"{"content":"","attachments":["9"]}"#);
    }
}
