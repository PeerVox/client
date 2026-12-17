//! DTO fédération côté client. Sources : `types.ts` (`FederationRegistryEntry` :52,
//! `PeeringSubscription` :1934, `PeeringNotification` :1950) et `docs/systems/api.md`.
//! Il n'existe pas de routes `/api/instances` ni `/api/federations` : la liste des instances
//! connectées est un état client, sauvegardé côté serveur sous forme de « registre ».
use serde::{Deserialize, Serialize};

/// Entrée du registre des instances distantes de l'utilisateur
/// (`GET`/`PUT /api/users/@me/federation-registry`). `status` reste une chaîne
/// (`connected|disconnected|unreachable|auth_expired`) pour réécrire telle quelle une valeur
/// que ce client ne connaît pas.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryEntry {
    pub origin: String,
    #[serde(default)]
    pub label: String,
    #[serde(default)]
    pub username: String,
    #[serde(default)]
    pub remote_user_id: String,
    #[serde(default)]
    pub status: String,
    #[serde(default)]
    pub added_at: i64,
    #[serde(default)]
    pub last_connected_at: Option<i64>,
    #[serde(default)]
    pub disconnected_at: Option<i64>,
    #[serde(default)]
    pub error_message: Option<String>,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryResponse {
    #[serde(default)]
    pub registry: Vec<RegistryEntry>,
    #[serde(default)]
    pub updated_at: i64,
}

/// Corps de `PUT` : refusé en `409` si `updated_at` n'est pas plus récent que celui du serveur.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RegistryPut<'a> {
    pub registry: &'a [RegistryEntry],
    pub updated_at: i64,
}

/// Demande de pairage sortante en attente d'approbation de l'admin
/// (`GET /api/federation/peering-subscriptions`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeeringSubscription {
    pub id: String,
    #[serde(default)]
    pub request_id: String,
    pub peer_origin: String,
    #[serde(default)]
    pub peer_instance_name: Option<String>,
    /// `friend_add | space_join | direct_message | instance_connect`.
    #[serde(default)]
    pub trigger_reason: String,
    #[serde(default)]
    pub trigger_target: String,
    #[serde(default)]
    pub created_at: i64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PeeringSubscriptionsResponse {
    #[serde(default)]
    pub subscriptions: Vec<PeeringSubscription>,
}

/// Issue d'un pairage (`GET /api/federation/peering-notifications`).
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PeeringNotification {
    pub id: String,
    /// `approved | denied | expired`.
    #[serde(default)]
    pub kind: String,
    pub peer_origin: String,
    #[serde(default)]
    pub trigger_reason: String,
    #[serde(default)]
    pub trigger_target: String,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub read_at: Option<i64>,
}

#[derive(Clone, Debug, Deserialize)]
pub struct PeeringNotificationsResponse {
    #[serde(default)]
    pub notifications: Vec<PeeringNotification>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn registry_roundtrips_unknown_status_and_nulls() {
        let j = r#"{"registry":[{"origin":"https://orbit.example","label":"Orbit","username":"erin@nova.example","remoteUserId":"9","status":"future_status","addedAt":5,"lastConnectedAt":null,"disconnectedAt":7,"errorMessage":null}],"updatedAt":42}"#;
        let r: RegistryResponse = serde_json::from_str(j).unwrap();
        assert_eq!(
            (r.updated_at, r.registry[0].status.as_str()),
            (42, "future_status")
        );
        let back = serde_json::to_value(RegistryPut {
            registry: &r.registry,
            updated_at: 43,
        })
        .unwrap();
        assert_eq!(back["registry"][0]["status"], "future_status");
        assert_eq!(back["registry"][0]["disconnectedAt"], 7);
        assert!(back["registry"][0]["lastConnectedAt"].is_null());
        assert_eq!(back["updatedAt"], 43);
    }
    #[test]
    fn peering_types_parse() {
        let s: PeeringSubscriptionsResponse = serde_json::from_str(r#"{"subscriptions":[{"id":"1","requestId":"2","peerOrigin":"https://p.example","peerInstanceName":null,"triggerReason":"friend_add","triggerTarget":"a@p.example","createdAt":3}]}"#).unwrap();
        assert_eq!(s.subscriptions[0].trigger_target, "a@p.example");
        let n: PeeringNotificationsResponse = serde_json::from_str(r#"{"notifications":[{"id":"1","kind":"approved","peerOrigin":"https://p.example","triggerReason":"space_join","triggerTarget":"x","createdAt":3,"readAt":null}]}"#).unwrap();
        assert_eq!(
            (n.notifications[0].kind.as_str(), n.notifications[0].read_at),
            ("approved", None)
        );
    }
}
