//! DTO des messages privés. Sources : `packages/shared/src/types.ts`
//! (`DmChannel` :595, `DmMessage(WithUser)` :610-632, `CreateDmRequest` :945,
//! `GroupDmUserIdentity` :974, `CreateGroupDmRequest` :980, `CreateDmMessageRequest` :985).
use crate::user::User;
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};

/// `DmChannel`. `lastMessage` reste brut (aperçu ou message complet selon le cas).
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DmChannelWire {
    pub id: String,
    /// Clé de conversation ; `null` seulement pour un groupe qu'aucune autre instance ne détient.
    #[serde(default)]
    pub federated_id: Option<String>,
    #[serde(default)]
    pub owner_id: Option<String>,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub members: Vec<User>,
    #[serde(default)]
    pub last_message: Option<Value>,
    /// Nom (groupes) ; `null` pour un 1-to-1.
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

/// `DmMessageWithUser` : pièces jointes, embeds et réactions ne sont pas lus ici.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DmMessageWire {
    pub id: String,
    pub dm_channel_id: String,
    pub user_id: String,
    #[serde(default)]
    pub content: Option<String>,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub edited_at: Option<i64>,
    /// `'user' | 'system'` ; absent = utilisateur.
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

/// `CreateDmRequest` : un utilisateur local (`userId`) OU distant (`homeUserId` + `homeInstance`).
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateDmRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub user_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub home_user_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub home_instance: Option<String>,
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GroupDmUserIdentity {
    pub id: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub home_user_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub home_instance: Option<String>,
}

/// `CreateGroupDmRequest` : 2 à 9 utilisateurs (+ l'appelant, 10 au plus). Pas de nom à la création.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateGroupDmRequest {
    pub users: Vec<GroupDmUserIdentity>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub from_dm_channel_id: Option<String>,
}

/// `CreateDmMessageRequest`, `content` seul (pas de pièces jointes ni de réponse en M2.1).
#[derive(Clone, Debug, Serialize)]
pub struct CreateDmMessageRequest {
    /// Le serveur exige du contenu ou des attachments (`content_required`).
    pub content: String,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub attachments: Vec<String>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dm_channel_parses_with_nulls_and_extras() {
        let d: DmChannelWire = serde_json::from_str(
            r#"{"id":"1","federatedId":"abc","ownerId":null,"ownerHomeUserId":null,"ownerHomeInstance":null,
                "createdAt":5,"members":[{"id":"7","username":"u","status":"online"}],
                "lastMessage":null,"name":null,"icon":null,"metadataUpdatedAt":9}"#,
        )
        .unwrap();
        assert_eq!((d.members.len(), d.name.as_deref()), (1, None));
        assert!(d.extra.contains_key("metadataUpdatedAt"));
        let g: DmChannelWire =
            serde_json::from_str(r#"{"id":"2","federatedId":null,"name":"équipe"}"#).unwrap();
        assert_eq!((g.federated_id, g.name.as_deref()), (None, Some("équipe")));
    }

    #[test]
    fn dm_message_parses_system_and_user() {
        let m: DmMessageWire = serde_json::from_str(
            r#"{"id":"5","dmChannelId":"1","userId":"7","content":"hi","createdAt":3,"type":"system",
                "attachments":[],"reactions":[]}"#,
        )
        .unwrap();
        assert_eq!(
            (m.dm_channel_id.as_str(), m.kind.as_deref()),
            ("1", Some("system"))
        );
    }

    #[test]
    fn requests_serialize_exactly() {
        let one = CreateDmRequest {
            user_id: Some("7".into()),
            ..Default::default()
        };
        assert_eq!(serde_json::to_string(&one).unwrap(), r#"{"userId":"7"}"#);
        let remote = CreateDmRequest {
            home_user_id: Some("9".into()),
            home_instance: Some("https://b.org".into()),
            ..Default::default()
        };
        assert_eq!(
            serde_json::to_string(&remote).unwrap(),
            r#"{"homeUserId":"9","homeInstance":"https://b.org"}"#
        );
        let g = CreateGroupDmRequest {
            users: vec![
                GroupDmUserIdentity {
                    id: "1".into(),
                    home_user_id: None,
                    home_instance: None,
                },
                GroupDmUserIdentity {
                    id: "2".into(),
                    home_user_id: Some("x".into()),
                    home_instance: Some("https://b.org".into()),
                },
            ],
            from_dm_channel_id: None,
        };
        assert_eq!(
            serde_json::to_string(&g).unwrap(),
            r#"{"users":[{"id":"1"},{"id":"2","homeUserId":"x","homeInstance":"https://b.org"}]}"#
        );
        assert_eq!(
            serde_json::to_string(&CreateDmMessageRequest {
                content: "a".into(),
                attachments: vec![]
            })
            .unwrap(),
            r#"{"content":"a"}"#
        );
    }
}
