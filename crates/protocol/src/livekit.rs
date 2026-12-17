//! DTO du jeton LiveKit. Sources : `packages/shared/src/types.ts` (`LiveKitTokenRequest` :936,
//! `LiveKitTokenResponse` :940) et `packages/server/src/routes/livekit.ts` (`POST /api/livekit/token`).
use serde::{Deserialize, Serialize};

/// Cible d'un jeton : salon vocal d'espace (`channelId`) ou appel DM (`dmChannelId`).
/// Le serveur n'accepte qu'un des deux champs ; `dmChannelId` l'emporte s'il est présent.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum LiveKitTarget {
    ChannelId(String),
    DmChannelId(String),
}

/// Réponse `200` : jeton JWT émis par le serveur (identité `{userId}:{username}`, TTL 1 h) et URL LiveKit.
#[derive(Clone, Deserialize)]
pub struct LiveKitTokenResponse {
    pub token: String,
    pub url: String,
}

// Le jeton est un secret : jamais dans les logs.
impl std::fmt::Debug for LiveKitTokenResponse {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("LiveKitTokenResponse")
            .field("token", &"***")
            .field("url", &self.url)
            .finish()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn target_serializes_single_camel_case_field() {
        assert_eq!(
            serde_json::to_string(&LiveKitTarget::ChannelId("5".into())).unwrap(),
            r#"{"channelId":"5"}"#
        );
        assert_eq!(
            serde_json::to_string(&LiveKitTarget::DmChannelId("6".into())).unwrap(),
            r#"{"dmChannelId":"6"}"#
        );
    }
    #[test]
    fn response_parses_and_hides_token_in_debug() {
        let r: LiveKitTokenResponse =
            serde_json::from_str(r#"{"token":"secret.jwt","url":"wss://lk.example"}"#).unwrap();
        assert_eq!(r.url, "wss://lk.example");
        assert!(!format!("{r:?}").contains("secret.jwt"));
    }
}
