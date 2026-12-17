//! DTO d'administration. Sources : `routes/settings.ts` (`/api/settings/instance`),
//! `routes/admin.ts` (`/api/admin/users`), `routes/invites.ts` (`/api/admin/invites`),
//! `routes/federation/handlers/approvals.ts` (`/api/federation/approval-requests`) et
//! `types.ts` (`AdminUser` :1371, `InviteLinkSummary` :2000, `ApprovalRequestSummary`).
//! Il n'existe ni `/api/admin/settings`, ni `/api/admin/peering`.
use serde::{Deserialize, Serialize};
use serde_json::{Map, Value};
use std::fmt;

/// Réglages d'instance (`GET/PATCH /api/settings/instance`, admin). Le serveur masque la clé
/// GIF (`****xxxx`). Les champs non listés sont conservés dans `extra`.
#[derive(Clone, Debug, Default, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InstanceSettings {
    #[serde(default)]
    pub instance_name: Option<String>,
    #[serde(default)]
    pub registration_open: Option<bool>,
    #[serde(default)]
    pub federated_registration_open: Option<bool>,
    #[serde(default)]
    pub discovery_enabled: Option<bool>,
    #[serde(default)]
    pub directory_enabled: Option<bool>,
    #[serde(default)]
    pub directory_browse_enabled: Option<bool>,
    #[serde(default)]
    pub support_card_enabled: Option<bool>,
    #[serde(default)]
    pub auto_accept_peering: Option<bool>,
    #[serde(flatten)]
    pub extra: Map<String, Value>,
}

impl InstanceSettings {
    /// `PATCH` répond les réglages à plat (le doc api.md annonce `{ settings }` : le code
    /// serveur renvoie l'objet seul) ; les deux formes sont acceptées.
    pub fn from_response(v: Value) -> Result<Self, serde_json::Error> {
        match v {
            Value::Object(mut m) if matches!(m.get("settings"), Some(Value::Object(_))) => {
                serde_json::from_value(m.remove("settings").unwrap_or_default())
            }
            v => serde_json::from_value(v),
        }
    }
}

/// Utilisateur vu par l'admin (`GET /api/admin/users`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminUser {
    pub id: String,
    pub username: String,
    #[serde(default)]
    pub display_name: Option<String>,
    #[serde(default)]
    pub is_admin: bool,
    #[serde(default)]
    pub is_deleted: bool,
    #[serde(default)]
    pub home_instance: Option<String>,
    #[serde(default)]
    pub created_at: i64,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdminUserList {
    #[serde(default)]
    pub users: Vec<AdminUser>,
    #[serde(default)]
    pub total: u64,
    #[serde(default)]
    pub page: u64,
    #[serde(default)]
    pub page_size: u64,
}

/// Filtres de liste (le serveur borne `page ≥ 1`, `pageSize` 1–100).
#[derive(Clone, Debug, Default)]
pub struct AdminUserQuery {
    pub q: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
    pub show_deleted: bool,
    pub home_instance: Option<String>,
    pub role: Option<String>,
    pub sort: Option<String>,
}

/// Mot de passe temporaire : secret, masqué dans `Debug`.
#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ResetPasswordResponse {
    pub temporary_password: String,
}
impl fmt::Debug for ResetPasswordResponse {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("ResetPasswordResponse { temporary_password: *** }")
    }
}

/// Lien d'invitation d'inscription (pas une invitation d'espace). `url` est construite par le
/// serveur : ne jamais l'assembler côté client.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InviteLinkSummary {
    pub id: String,
    pub token: String,
    pub name: String,
    /// `active | expired | exhausted | revoked`.
    pub status: String,
    #[serde(default)]
    pub max_uses: Option<u64>,
    #[serde(default)]
    pub used_count: u64,
    #[serde(default)]
    pub expires_at: Option<i64>,
    #[serde(default)]
    pub revoked_at: Option<i64>,
    #[serde(default)]
    pub created_by: String,
    #[serde(default)]
    pub created_by_username: Option<String>,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub last_redeemed_at: Option<i64>,
    #[serde(default)]
    pub url: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InviteRedemption {
    pub id: String,
    #[serde(default)]
    pub user_id: Option<String>,
    #[serde(default)]
    pub registrant_username: String,
    #[serde(default)]
    pub current_username: Option<String>,
    #[serde(default)]
    pub is_deleted: bool,
    #[serde(default)]
    pub redeemed_at: i64,
}

/// `POST /api/admin/invites` : `name` 1–64, `maxUses` `null` = illimité, `expiresAt` `null` =
/// jamais (sinon ms, strictement dans le futur).
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateInvite {
    pub name: String,
    pub max_uses: Option<u64>,
    pub expires_at: Option<i64>,
}

/// `PATCH` partiel : `None` = champ absent ; `Some(None)` = `null` (illimité / jamais).
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateInvite {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_uses: Option<Option<u64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<Option<i64>>,
}

/// Mêmes champs que `UpdateInvite` sans le nom.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReinstateInvite {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_uses: Option<Option<u64>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub expires_at: Option<Option<i64>>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReinstateResult {
    pub invite: InviteLinkSummary,
    /// `true` si l'ancien lien est invalide (le jeton a changé).
    #[serde(default)]
    pub token_rotated: bool,
}

/// Utilisateur à l'origine d'une demande de pairage sortante.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalSubscriber {
    pub id: String,
    pub user_id: String,
    pub username: String,
    pub trigger_reason: String,
    pub trigger_target: String,
    #[serde(default)]
    pub created_at: i64,
}

/// Demande de pairage en attente d'approbation de l'admin.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApprovalRequest {
    pub id: String,
    /// `inbound | outbound`.
    pub direction: String,
    pub origin: String,
    #[serde(default)]
    pub instance_name: Option<String>,
    #[serde(default)]
    pub requested_at: i64,
    #[serde(default)]
    pub expires_at: i64,
    /// Présent uniquement sur les demandes sortantes.
    #[serde(default)]
    pub subscribers: Option<Vec<ApprovalSubscriber>>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct ApprovalRequestsResponse {
    #[serde(default)]
    pub requests: Vec<ApprovalRequest>,
}

/// Issue d'une approbation. `peer_status` (`active | awaiting_approval`) : demandes sortantes.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApproveResult {
    #[serde(default)]
    pub success: bool,
    #[serde(default)]
    pub peer_status: Option<String>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn settings_accept_flat_and_wrapped() {
        let flat = serde_json::json!({"instanceName":"N","registrationOpen":true,"gifApiKey":"****abcd","maxUploadSizeMb":50});
        let s = InstanceSettings::from_response(flat.clone()).unwrap();
        assert_eq!(
            (s.instance_name.as_deref(), s.registration_open),
            (Some("N"), Some(true))
        );
        assert_eq!(s.extra["maxUploadSizeMb"], 50);
        let w = InstanceSettings::from_response(serde_json::json!({"settings":flat})).unwrap();
        assert_eq!(w.instance_name.as_deref(), Some("N"));
    }
    #[test]
    fn password_is_masked_in_debug() {
        let r: ResetPasswordResponse =
            serde_json::from_str(r#"{"temporaryPassword":"hunter2xyz"}"#).unwrap();
        assert!(!format!("{r:?}").contains("hunter2"));
        assert_eq!(r.temporary_password, "hunter2xyz");
    }
    #[test]
    fn invite_patch_distinguishes_absent_and_null() {
        let p = UpdateInvite {
            name: None,
            max_uses: Some(None),
            expires_at: None,
        };
        assert_eq!(
            serde_json::to_value(&p).unwrap(),
            serde_json::json!({"maxUses":null})
        );
        let p = UpdateInvite {
            name: Some("x".into()),
            max_uses: Some(Some(3)),
            expires_at: Some(Some(9)),
        };
        assert_eq!(
            serde_json::to_value(&p).unwrap(),
            serde_json::json!({"name":"x","maxUses":3,"expiresAt":9})
        );
        assert_eq!(
            serde_json::to_value(ReinstateInvite::default()).unwrap(),
            serde_json::json!({})
        );
        let c = serde_json::to_value(CreateInvite {
            name: "n".into(),
            max_uses: None,
            expires_at: None,
        })
        .unwrap();
        assert_eq!(
            c,
            serde_json::json!({"name":"n","maxUses":null,"expiresAt":null})
        );
    }
    #[test]
    fn approvals_parse_both_directions() {
        let r: ApprovalRequestsResponse = serde_json::from_str(r#"{"requests":[
          {"id":"1","direction":"inbound","origin":"https://a.example","instanceName":null,"requestedAt":1,"expiresAt":2},
          {"id":"2","direction":"outbound","origin":"https://b.example","requestedAt":1,"expiresAt":2,
           "subscribers":[{"id":"9","userId":"7","username":"u","triggerReason":"friend_add","triggerTarget":"x@b.example","createdAt":1}]}]}"#).unwrap();
        assert!(r.requests[0].subscribers.is_none());
        assert_eq!(r.requests[1].subscribers.as_ref().unwrap()[0].username, "u");
    }
    #[test]
    fn invite_summary_and_user_parse() {
        let i: InviteLinkSummary = serde_json::from_str(r#"{"id":"1","token":"t","name":"n","status":"active","maxUses":null,"usedCount":0,"expiresAt":null,"revokedAt":null,"createdBy":"2","createdByUsername":"Deleted User","createdAt":1,"lastRedeemedAt":null,"url":"https://h/register?invite=t"}"#).unwrap();
        assert_eq!((i.max_uses, i.status.as_str()), (None, "active"));
        let l: AdminUserList = serde_json::from_str(r#"{"users":[{"id":"1","username":"u","displayName":null,"isAdmin":true,"isDeleted":false,"homeInstance":null,"createdAt":1}],"total":1,"page":1,"pageSize":50}"#).unwrap();
        assert!(l.users[0].is_admin);
    }
}
