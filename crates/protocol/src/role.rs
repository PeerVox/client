//! DTO des rôles et des overrides de canal. Sources : `packages/shared/src/types.ts:252`
//! (`Role`), `routes/spaces.ts:971-1275` (rôles), `routes/channels.ts:541-720` (overrides).
use serde::{Deserialize, Serialize};

/// `Role`. `permissions` n'est envoyé qu'aux spectateurs qui gèrent les rôles
/// (`MANAGE_ROLES`, `utils/permissionDataView.ts:37-49`) : `None` sinon.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleWire {
    pub id: String,
    pub space_id: String,
    pub name: String,
    #[serde(default)]
    pub color: String,
    /// @everyone (id == space_id) est à 0, les autres rôles à 1 ou plus.
    #[serde(default)]
    pub position: i32,
    #[serde(default)]
    pub permissions: Option<String>,
    #[serde(default)]
    pub is_everyone: bool,
    #[serde(default)]
    pub created_at: i64,
}

/// `POST /api/spaces/:id/roles` (spaces.ts:971). Sans `permissions`, le serveur applique
/// les droits par défaut de @everyone limités à ceux de l'appelant.
#[derive(Clone, Debug, Default, Serialize)]
pub struct CreateRoleRequest {
    pub name: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub permissions: Option<String>,
}

/// `PATCH /api/spaces/:id/roles/:roleId` (spaces.ts:1047). Tous les champs sont facultatifs ;
/// aucun champ ⇒ 400 `no_fields_to_update`. `permissions_version` (voir
/// `permissions::role_permissions_version`) protège d'une édition concurrente (409
/// `role_permissions_conflict`).
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateRoleRequest {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub position: Option<i32>,
    /// Place le rôle juste au-dessus / en dessous du rôle indiqué.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub above: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub below: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub permissions: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub permissions_version: Option<String>,
}

/// `POST /api/spaces/:id/members/:uid/roles` `{ roleId }` (spaces.ts:1235).
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AssignRoleRequest {
    pub role_id: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum OverrideTarget {
    Role,
    Member,
}

impl OverrideTarget {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Role => "role",
            Self::Member => "member",
        }
    }
}

/// Entrée de `GET /api/channels/:id/overrides` (MANAGE_ROLES requis, channels.ts:541).
/// `allow`/`deny` : chaînes décimales ; `version` : voir `permissions::override_version`.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OverrideWire {
    pub channel_id: String,
    pub target_type: String,
    pub target_id: String,
    pub allow: String,
    pub deny: String,
    #[serde(default)]
    pub version: Option<String>,
}

/// `PUT /api/channels/:id/overrides` (channels.ts:572). `version` : version lue du
/// remplacement (ou `none` si la cible n'a pas d'override) ; absente = pas de contrôle.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct OverridePutBody {
    pub target_type: OverrideTarget,
    pub target_id: String,
    pub allow: String,
    pub deny: String,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub version: Option<String>,
}

/// Réponse du `PUT` : `{ success, version }` (channels.ts:626).
#[derive(Clone, Debug, Deserialize)]
pub struct OverridePutResponse {
    pub success: bool,
    #[serde(default)]
    pub version: Option<String>,
}

/// Corps de `POST /api/channels/:id/overrides/sync`.
#[derive(Clone, Debug, Serialize)]
pub struct OverrideSyncRequest {
    pub version: String,
}

/// Réponse de synchronisation des overrides de catégorie.
#[derive(Clone, Debug, Deserialize, PartialEq, Eq)]
pub struct OverrideSyncResponse {
    pub success: bool,
    pub version: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn role_parses_with_and_without_permissions() {
        let r: RoleWire = serde_json::from_str(
            r##"{"id":"5","spaceId":"1","name":"Mod","color":"#fff","position":2,"isEveryone":false,"createdAt":9}"##,
        )
        .unwrap();
        assert_eq!((r.position, r.permissions), (2, None)); // spectateur sans MANAGE_ROLES
        let r: RoleWire = serde_json::from_str(r#"{"id":"1","spaceId":"1","name":"@everyone","position":0,"permissions":"1026","isEveryone":true}"#).unwrap();
        assert!(r.is_everyone && r.permissions.as_deref() == Some("1026"));
    }

    #[test]
    fn request_bodies_serialize_exactly() {
        assert_eq!(
            serde_json::to_string(&CreateRoleRequest {
                name: "a".into(),
                ..Default::default()
            })
            .unwrap(),
            r#"{"name":"a"}"#
        );
        let u = UpdateRoleRequest {
            position: Some(3),
            permissions: Some("2".into()),
            permissions_version: Some("v".into()),
            ..Default::default()
        };
        assert_eq!(
            serde_json::to_string(&u).unwrap(),
            r#"{"position":3,"permissions":"2","permissionsVersion":"v"}"#
        );
        assert_eq!(
            serde_json::to_string(&UpdateRoleRequest {
                above: Some("7".into()),
                ..Default::default()
            })
            .unwrap(),
            r#"{"above":"7"}"#
        );
        assert_eq!(
            serde_json::to_string(&AssignRoleRequest {
                role_id: "5".into()
            })
            .unwrap(),
            r#"{"roleId":"5"}"#
        );
        let o = OverridePutBody {
            target_type: OverrideTarget::Role,
            target_id: "5".into(),
            allow: "1024".into(),
            deny: "0".into(),
            version: Some("none".into()),
        };
        assert_eq!(
            serde_json::to_string(&o).unwrap(),
            r#"{"targetType":"role","targetId":"5","allow":"1024","deny":"0","version":"none"}"#
        );
    }

    #[test]
    fn category_sync_contract() {
        let request = OverrideSyncRequest {
            version: "v1".into(),
        };
        assert_eq!(
            serde_json::to_value(request).unwrap(),
            serde_json::json!({"version":"v1"})
        );
        let response: OverrideSyncResponse =
            serde_json::from_str(r#"{"success":true,"version":"v2"}"#).unwrap();
        assert!(response.success);
        assert_eq!(response.version, "v2");
    }
}
