//! DTO des invitations et demandes d'adhésion. Sources : `packages/shared/src/types.ts`
//! (`InvitePreview` :146, `JoinRequest` :216, `JoinSpaceRequest` :932) et
//! `packages/server/src/routes/{spaces,explore}.ts`.
use crate::user::User;
use serde::{Deserialize, Serialize};

/// `JoinSpaceRequest` : corps de `POST /api/spaces/join`.
#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct JoinSpaceRequest {
    pub invite_code: String,
}

/// Réponse de `POST /api/spaces/:id/invite` : `{ inviteCode }` (spaces.ts:753).
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InviteCodeResponse {
    pub invite_code: String,
}

/// `InvitePreview` (types.ts:146-161).
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InvitePreview {
    pub space_id: String,
    pub space_name: String,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub member_count: u32,
    #[serde(default)]
    pub instance_name: String,
    /// `public | request | private` ; absent d'une instance ancienne (types.ts:154-160).
    #[serde(default)]
    pub visibility: Option<String>,
}

/// `JoinRequest` (types.ts:216-226) ; `status` : `pending | accepted | declined`.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct JoinRequestWire {
    pub id: String,
    pub space_id: String,
    pub user_id: String,
    #[serde(default)]
    pub message: Option<String>,
    pub status: String,
    #[serde(default)]
    pub decided_by: Option<String>,
    #[serde(default)]
    pub created_at: i64,
    #[serde(default)]
    pub decided_at: Option<i64>,
    #[serde(default)]
    pub user: Option<User>,
}

/// Réponse de `GET /api/spaces/:id/join-requests` : `{ requests }` (explore.ts:424).
#[derive(Clone, Debug, Deserialize)]
pub struct JoinRequestsResponse {
    pub requests: Vec<JoinRequestWire>,
}

/// Corps de `POST /api/spaces/:id/request-join` : `{ message? }` (explore.ts:315).
#[derive(Clone, Debug, Default, Serialize)]
pub struct RequestJoinBody {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub message: Option<String>,
}

/// Décision sur une demande : `PATCH …/join-requests/:id` `{ action }` (explore.ts:428).
/// Le serveur dit `decline` (et non `reject`).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum JoinDecision {
    Accept,
    Decline,
}

#[derive(Clone, Debug, Serialize)]
pub struct JoinDecisionBody {
    pub action: JoinDecision,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bodies_serialize_exactly() {
        assert_eq!(
            serde_json::to_string(&JoinSpaceRequest {
                invite_code: "ab".into()
            })
            .unwrap(),
            r#"{"inviteCode":"ab"}"#
        );
        assert_eq!(
            serde_json::to_string(&RequestJoinBody::default()).unwrap(),
            "{}"
        );
        assert_eq!(
            serde_json::to_string(&RequestJoinBody {
                message: Some("hi".into())
            })
            .unwrap(),
            r#"{"message":"hi"}"#
        );
        assert_eq!(
            serde_json::to_string(&JoinDecisionBody {
                action: JoinDecision::Decline
            })
            .unwrap(),
            r#"{"action":"decline"}"#
        );
        assert_eq!(
            serde_json::to_string(&JoinDecisionBody {
                action: JoinDecision::Accept
            })
            .unwrap(),
            r#"{"action":"accept"}"#
        );
    }

    #[test]
    fn responses_parse() {
        let p: InvitePreview = serde_json::from_str(
            r#"{"spaceId":"1","spaceName":"S","description":null,"icon":null,"avatarColor":null,"memberCount":3,"instanceName":"I"}"#,
        )
        .unwrap();
        assert_eq!((p.member_count, p.visibility), (3, None)); // instance ancienne : visibility absente
        let r: JoinRequestsResponse = serde_json::from_str(
            r#"{"requests":[{"id":"9","spaceId":"1","userId":"7","message":null,"status":"pending","decidedBy":null,"createdAt":5,"decidedAt":null,
                "user":{"id":"7","username":"u","status":"online"}}]}"#,
        )
        .unwrap();
        assert_eq!(
            (r.requests[0].status.as_str(), r.requests[0].user.is_some()),
            ("pending", true)
        );
        let c: InviteCodeResponse = serde_json::from_str(r#"{"inviteCode":"a3f1b2c4"}"#).unwrap();
        assert_eq!(c.invite_code, "a3f1b2c4");
    }
}
