//! Statuts de présence. Sources : `types.ts` (`UserStatus` :64, `ChosenUserStatus` :66,
//! événement `presence_update` :701 et :745) et `docs/systems/activity-presence.md`.
use serde::Serialize;

/// Statut vu des autres : `offline` = aucune connexion (jamais choisi par l'utilisateur).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum UserStatus {
    Online,
    Idle,
    Dnd,
    #[default]
    Offline,
}
impl UserStatus {
    /// `None` pour une valeur inconnue (le serveur peut en ajouter).
    pub fn parse(s: &str) -> Option<Self> {
        Some(match s {
            "online" => Self::Online,
            "idle" => Self::Idle,
            "dnd" => Self::Dnd,
            "offline" => Self::Offline,
            _ => return None,
        })
    }
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Online => "online",
            Self::Idle => "idle",
            Self::Dnd => "dnd",
            Self::Offline => "offline",
        }
    }
}

/// Statut que l'utilisateur peut choisir : tout sauf `offline` (`status_invalid` sinon).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum ChosenStatus {
    Online,
    Idle,
    Dnd,
}
impl From<ChosenStatus> for UserStatus {
    fn from(c: ChosenStatus) -> Self {
        match c {
            ChosenStatus::Online => Self::Online,
            ChosenStatus::Idle => Self::Idle,
            ChosenStatus::Dnd => Self::Dnd,
        }
    }
}

/// Corps de `PATCH /api/users/@me` limité au statut.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct StatusPatch {
    pub status: ChosenStatus,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parse_roundtrip_and_unknown() {
        for s in ["online", "idle", "dnd", "offline"] {
            assert_eq!(UserStatus::parse(s).unwrap().as_str(), s);
        }
        assert_eq!(UserStatus::parse("invisible"), None);
        assert_eq!(UserStatus::default(), UserStatus::Offline);
    }
    #[test]
    fn chosen_status_serializes_lowercase_and_has_no_offline() {
        assert_eq!(
            serde_json::to_string(&StatusPatch {
                status: ChosenStatus::Dnd
            })
            .unwrap(),
            r#"{"status":"dnd"}"#
        );
        assert_eq!(UserStatus::from(ChosenStatus::Idle), UserStatus::Idle);
    }
}
