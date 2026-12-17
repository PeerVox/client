//! Réglages de notification par espace et par canal. Sources : `types.ts` (`NotificationSetting`
//! :375, `UpdateNotificationSettingRequest` :393) et `docs/systems/api.md` (« Notification
//! settings »). Routes réelles : `GET /api/users/@me/notification-settings` et
//! `PATCH /api/{spaces,channels}/:id/notification-settings`.
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum NotificationLevel {
    All,
    /// Défaut d'un espace sans choix.
    #[default]
    Mentions,
    Nothing,
}
impl<'de> Deserialize<'de> for NotificationLevel {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        // Valeur future : on retombe sur le défaut du serveur plutôt que d'échouer.
        Ok(match String::deserialize(d)?.as_str() {
            "all" => Self::All,
            "nothing" => Self::Nothing,
            _ => Self::Mentions,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
pub enum MuteDuration {
    #[serde(rename = "1h")]
    OneHour,
    #[serde(rename = "8h")]
    EightHours,
    #[serde(rename = "24h")]
    TwentyFourHours,
    #[serde(rename = "indefinite")]
    Indefinite,
}

/// `NotificationSetting` ; `channel_id == None` : réglage de l'espace entier.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NotificationSettingWire {
    pub space_id: String,
    #[serde(default)]
    pub channel_id: Option<String>,
    /// `None` : pas de choix (le canal hérite de l'espace, l'espace utilise `mentions`).
    #[serde(default)]
    pub level: Option<NotificationLevel>,
    #[serde(default)]
    pub muted: bool,
    /// Fin d'une sourdine temporaire (ms, horloge serveur) ; `None` avec `muted` : sans limite.
    #[serde(default)]
    pub muted_until: Option<i64>,
    /// Absents des serveurs antérieurs à MENTION_EVERYONE ; réservés aux réglages d'espace.
    #[serde(default)]
    pub suppress_everyone: bool,
    #[serde(default)]
    pub suppress_roles: bool,
    #[serde(default)]
    pub updated_at: i64,
}

#[derive(Clone, Debug, Deserialize)]
pub struct NotificationSettingsResponse {
    pub settings: Vec<NotificationSettingWire>,
}

/// Corps des `PATCH` : seuls les champs présents changent. `level: Some(None)` efface le choix
/// (`null`), `mute: Some(None)` lève la sourdine. `suppress_*` : espaces uniquement (sinon
/// `400 validation_failed`) ; au moins un champ est requis.
#[derive(Clone, Debug, Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct UpdateNotificationSetting {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub level: Option<Option<NotificationLevel>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub mute: Option<Option<MuteDuration>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suppress_everyone: Option<bool>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub suppress_roles: Option<bool>,
}
impl UpdateNotificationSetting {
    pub fn is_empty(&self) -> bool {
        self.level.is_none()
            && self.mute.is_none()
            && self.suppress_everyone.is_none()
            && self.suppress_roles.is_none()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn j(u: UpdateNotificationSetting) -> String {
        serde_json::to_string(&u).unwrap()
    }
    #[test]
    fn patch_body_distinguishes_absent_from_null() {
        assert_eq!(j(UpdateNotificationSetting::default()), "{}");
        assert!(UpdateNotificationSetting::default().is_empty());
        let u = UpdateNotificationSetting {
            level: Some(Some(NotificationLevel::Nothing)),
            mute: Some(Some(MuteDuration::EightHours)),
            ..Default::default()
        };
        assert_eq!(j(u), r#"{"level":"nothing","mute":"8h"}"#);
        let clear = UpdateNotificationSetting {
            level: Some(None),
            mute: Some(None),
            suppress_roles: Some(true),
            ..Default::default()
        };
        assert_eq!(
            j(clear),
            r#"{"level":null,"mute":null,"suppressRoles":true}"#
        );
        assert!(!UpdateNotificationSetting {
            mute: Some(None),
            ..Default::default()
        }
        .is_empty());
    }
    #[test]
    fn durations_serialize_as_server_literals() {
        let s = |d| serde_json::to_string(&d).unwrap();
        assert_eq!(s(MuteDuration::OneHour), r#""1h""#);
        assert_eq!(s(MuteDuration::TwentyFourHours), r#""24h""#);
        assert_eq!(s(MuteDuration::Indefinite), r#""indefinite""#);
    }
    #[test]
    fn setting_parses_with_old_server_defaults() {
        let s: NotificationSettingWire = serde_json::from_str(r#"{"spaceId":"1","channelId":null,"level":null,"muted":true,"mutedUntil":99,"updatedAt":5}"#).unwrap();
        assert_eq!(
            (s.channel_id, s.level, s.muted, s.muted_until),
            (None, None, true, Some(99))
        );
        assert!(!s.suppress_everyone && !s.suppress_roles);
        let c: NotificationSettingWire = serde_json::from_str(r#"{"spaceId":"1","channelId":"7","level":"all","muted":false,"mutedUntil":null,"updatedAt":6}"#).unwrap();
        assert_eq!(
            (c.channel_id.as_deref(), c.level),
            (Some("7"), Some(NotificationLevel::All))
        );
        let f: NotificationSettingWire =
            serde_json::from_str(r#"{"spaceId":"1","level":"future"}"#).unwrap();
        assert_eq!(f.level, Some(NotificationLevel::Mentions));
    }
}
