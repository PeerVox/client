//! Invitation d'espace envoyée à un ami par DM. Sources : `routes/dm.ts` (`POST
//! /api/dm/space-invite`), `types.ts` (`SpaceInviteRequest` :993, `SpaceInviteResponse` :1004,
//! `SpaceInviteSystemPayload` :1011) et spaces.md « Direct Friend Invitation ».
//! Il n'y a pas d'événement de relais dédié : la carte voyage comme un message DM système
//! (`type: 'system'`, `content` JSON), relayé de serveur à serveur comme tout message.
use crate::dm::DmMessageWire;
use serde::{Deserialize, Serialize};

/// Ami invité : id local, ou identité fédérée (`homeUserId` + `homeInstance`).
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(untagged)]
pub enum SpaceInviteTarget {
    Local {
        #[serde(rename = "userId")]
        user_id: String,
    },
    Federated {
        #[serde(rename = "homeUserId")]
        home_user_id: String,
        #[serde(rename = "homeInstance")]
        home_instance: String,
    },
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceInviteRequest {
    pub target: SpaceInviteTarget,
    pub space_id: String,
    /// `""` si l'espace est sur l'instance qui reçoit la requête, sinon l'origine absolue.
    pub space_instance_origin: String,
    pub invite_code: String,
}

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceInviteResponse {
    pub dm_channel_id: String,
    pub message_id: String,
    pub message: DmMessageWire,
}

/// Aperçu figé de l'espace dans la carte.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceInviteSnapshot {
    pub space_name: String,
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub avatar_color: Option<String>,
    #[serde(default)]
    pub member_count: u64,
    #[serde(default)]
    pub description: Option<String>,
    #[serde(default)]
    pub instance_name: String,
}

/// Contenu d'un message DM système `space_invite`.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SpaceInviteCard {
    pub space_id: String,
    pub space_instance_origin: String,
    pub invite_code: String,
    pub snapshot: SpaceInviteSnapshot,
}

impl SpaceInviteCard {
    /// `None` si le contenu n'est pas une carte `space_invite` valide (autre événement système,
    /// texte libre, champ obligatoire manquant ou vide).
    pub fn parse(content: &str) -> Option<Self> {
        let v: serde_json::Value = serde_json::from_str(content).ok()?;
        if v.get("event")?.as_str()? != "space_invite" {
            return None;
        }
        let c: Self = serde_json::from_value(v).ok()?;
        (!c.space_id.is_empty() && !c.invite_code.is_empty()).then_some(c)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn request_wire_for_local_and_federated_targets() {
        let mk = |target| {
            serde_json::to_value(SpaceInviteRequest {
                target,
                space_id: "5".into(),
                space_instance_origin: "".into(),
                invite_code: "abc".into(),
            })
            .unwrap()
        };
        let l = mk(SpaceInviteTarget::Local {
            user_id: "7".into(),
        });
        assert_eq!(l["target"], serde_json::json!({"userId":"7"}));
        assert_eq!(
            (
                l["spaceId"].as_str(),
                l["spaceInstanceOrigin"].as_str(),
                l["inviteCode"].as_str()
            ),
            (Some("5"), Some(""), Some("abc"))
        );
        let f = mk(SpaceInviteTarget::Federated {
            home_user_id: "9".into(),
            home_instance: "orbit.example".into(),
        });
        assert_eq!(
            f["target"],
            serde_json::json!({"homeUserId":"9","homeInstance":"orbit.example"})
        );
    }
    const CARD: &str = r#"{"event":"space_invite","spaceId":"5","spaceInstanceOrigin":"https://z.example","inviteCode":"abc","snapshot":{"spaceName":"S","icon":null,"avatarColor":null,"memberCount":3,"description":null,"instanceName":"Z"}}"#;
    #[test]
    fn card_parses_and_rejects_other_content() {
        let c = SpaceInviteCard::parse(CARD).unwrap();
        assert_eq!(
            (
                c.space_id.as_str(),
                c.snapshot.member_count,
                c.snapshot.space_name.as_str()
            ),
            ("5", 3, "S")
        );
        assert!(SpaceInviteCard::parse("bonjour").is_none());
        assert!(SpaceInviteCard::parse(r#"{"event":"member_add","spaceId":"5"}"#).is_none());
        assert!(SpaceInviteCard::parse(
            &CARD.replace(r#""inviteCode":"abc""#, r#""inviteCode":"""#)
        )
        .is_none());
        assert!(SpaceInviteCard::parse(
            &CARD.replace(r#""snapshot":{"spaceName":"S","#, r#""snapshot":{"#)
        )
        .is_none());
    }
}
