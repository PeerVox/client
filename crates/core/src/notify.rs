//! Réglages de notification (par espace/canal), règle « ce message alerte-t-il ? » et
//! passerelle Ne pas déranger. Reprise de `resolveChannelNotificationPolicy` (types.ts:438),
//! `isMessageAlert`/`isAlertAllowed` (`utils/notificationFilters.ts`) et du scanner de
//! mentions (`shared/src/mentions.ts`). Il n'existe ni horaire DND ni route `/settings/dnd` :
//! Ne pas déranger est le statut choisi `dnd`.
use bs_protocol::{NotificationLevel, NotificationSettingWire, Snowflake, UserStatus};
use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NotificationSetting {
    pub level: Option<NotificationLevel>,
    pub muted: bool,
    pub muted_until: Option<i64>,
    pub suppress_everyone: bool,
    pub suppress_roles: bool,
    pub updated_at: i64,
}
impl NotificationSetting {
    /// Sourdine en vigueur à `now` (ms).
    pub fn mute_active(&self, now: i64) -> bool {
        self.muted && self.muted_until.is_none_or(|t| t > now)
    }
    /// Plus aucun choix : le serveur ne le stocke pas (et le pousse ainsi pour l'effacer).
    fn is_blank(&self) -> bool {
        self.level.is_none() && !self.muted && !self.suppress_everyone && !self.suppress_roles
    }
}

/// Réglage effectif d'un canal après héritage.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChannelPolicy {
    pub level: NotificationLevel,
    pub muted: bool,
    pub suppress_everyone: bool,
    pub suppress_roles: bool,
}
impl Default for ChannelPolicy {
    fn default() -> Self {
        Self {
            level: NotificationLevel::Mentions,
            muted: false,
            suppress_everyone: false,
            suppress_roles: false,
        }
    }
}

#[derive(Default)]
struct Inner {
    spaces: HashMap<Snowflake, NotificationSetting>,
    channels: HashMap<Snowflake, NotificationSetting>,
}

#[derive(Clone, Default)]
pub struct NotificationStore(Arc<RwLock<Inner>>);

fn sf(s: &str) -> Option<Snowflake> {
    Snowflake::parse(s).ok()
}

impl NotificationStore {
    pub fn new() -> Self {
        Self::default()
    }
    /// Charge la liste complète (remplace tout).
    pub fn replace(&self, all: &[NotificationSettingWire]) {
        {
            let mut g = self.0.write().unwrap();
            g.spaces.clear();
            g.channels.clear();
        }
        for w in all {
            self.apply(w);
        }
    }
    /// Fusion « dernier écrit gagne » sur `updatedAt` ; un réglage sans choix est supprimé.
    /// `true` si l'état a changé.
    pub fn apply(&self, w: &NotificationSettingWire) -> bool {
        let Some(space) = sf(&w.space_id) else {
            return false;
        };
        let key = match w.channel_id.as_deref() {
            None => None,
            Some(c) => match sf(c) {
                Some(c) => Some(c),
                None => return false,
            },
        };
        let new = NotificationSetting {
            level: w.level,
            muted: w.muted,
            muted_until: w.muted_until,
            suppress_everyone: w.suppress_everyone,
            suppress_roles: w.suppress_roles,
            updated_at: w.updated_at,
        };
        let mut g = self.0.write().unwrap();
        let (map, id) = match key {
            None => (&mut g.spaces, space),
            Some(c) => (&mut g.channels, c),
        };
        if map
            .get(&id)
            .is_some_and(|old| old.updated_at >= new.updated_at)
        {
            return false;
        }
        if new.is_blank() {
            map.remove(&id).is_some()
        } else {
            map.insert(id, new);
            true
        }
    }
    pub fn space(&self, space: Snowflake) -> Option<NotificationSetting> {
        self.0.read().unwrap().spaces.get(&space).cloned()
    }
    pub fn channel(&self, channel: Snowflake) -> Option<NotificationSetting> {
        self.0.read().unwrap().channels.get(&channel).cloned()
    }
    /// Règle d'héritage : niveau du canal, sinon de l'espace, sinon `mentions` ; muet si la
    /// sourdine du canal ou de l'espace est en vigueur. Les `suppress*` viennent de l'espace.
    pub fn policy(&self, space: Snowflake, channel: Snowflake, now: i64) -> ChannelPolicy {
        let g = self.0.read().unwrap();
        let (sp, ch) = (g.spaces.get(&space), g.channels.get(&channel));
        ChannelPolicy {
            level: ch
                .and_then(|c| c.level)
                .or_else(|| sp.and_then(|s| s.level))
                .unwrap_or_default(),
            muted: ch.is_some_and(|c| c.mute_active(now)) || sp.is_some_and(|s| s.mute_active(now)),
            suppress_everyone: sp.is_some_and(|s| s.suppress_everyone),
            suppress_roles: sp.is_some_and(|s| s.suppress_roles),
        }
    }
}

/// Façon dont un message mentionne le lecteur.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MessageMentions {
    /// Jeton `<@id>` du lecteur, hors code.
    pub direct: bool,
    /// `mentionEveryone` posé par le serveur (jamais lu dans le texte).
    pub everyone: bool,
    /// Un rôle du lecteur figure dans `mentionRoleIds`.
    pub role: bool,
}

/// `<@id>` pour `user_id` dans `content`, hors blocs ``` et segments `code`.
pub fn mentions_user(content: &str, user_id: &str) -> bool {
    let b = content.as_bytes();
    let (mut i, id_ok) = (0, |c: u8| {
        c.is_ascii_alphanumeric() || c == b'_' || c == b'-'
    });
    while i < b.len() {
        if b[i..].starts_with(b"```") {
            if let Some(end) = content[i + 3..].find("```") {
                i += 3 + end + 3;
                continue;
            }
        }
        if b[i] == b'`' {
            let run = b[i + 1..].iter().take_while(|&&c| c != b'`').count();
            if run > 0 && b.get(i + 1 + run) == Some(&b'`') {
                i += run + 2;
                continue;
            }
        }
        if b[i..].starts_with(b"<@") && b.get(i + 2) != Some(&b'&') {
            let len = b[i + 2..].iter().take_while(|&&c| id_ok(c)).count();
            if len > 0
                && b.get(i + 2 + len) == Some(&b'>')
                && &content[i + 2..i + 2 + len] == user_id
            {
                return true;
            }
        }
        i += 1;
    }
    false
}

pub struct MessageAlertInput {
    pub authored_by_self: bool,
    pub is_dm: bool,
    /// Préférence « son pour chaque message » : élargit le son seulement, jamais une
    /// notification système ; seulement pour un canal en `mentions`.
    pub all_channels: bool,
    pub policy: ChannelPolicy,
    pub mentions: MessageMentions,
}

/// Le message alerte-t-il l'utilisateur (avant la passerelle DND) ?
pub fn is_message_alert(i: &MessageAlertInput) -> bool {
    if i.authored_by_self {
        return false;
    }
    if i.is_dm {
        return true;
    }
    if i.policy.muted {
        return false;
    }
    match i.policy.level {
        NotificationLevel::Nothing => false,
        NotificationLevel::All => true,
        NotificationLevel::Mentions => {
            i.all_channels
                || i.mentions.direct
                || (i.mentions.everyone && !i.policy.suppress_everyone)
                || (i.mentions.role && !i.policy.suppress_roles)
        }
    }
}

/// Alertes qui attirent l'attention (son et notification système).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AlertKind {
    Message,
    IncomingCall,
}

/// Passerelle Ne pas déranger : toute alerte est retenue en `dnd` ; un statut inconnu
/// (`None`, aucun utilisateur chargé) ne retient rien.
pub fn is_alert_allowed(_kind: AlertKind, own_status: Option<UserStatus>) -> bool {
    own_status != Some(UserStatus::Dnd)
}

/// Message qui mérite d'attirer l'attention (règles de niveau et DND déjà appliquées).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Alert {
    /// Canal ou DM du message (clé de `MessageStore`).
    pub conversation: Snowflake,
    pub is_dm: bool,
    pub message: Snowflake,
    pub author: Snowflake,
    /// Début du texte (80 caractères au plus).
    pub preview: String,
}

/// File des alertes levées par les événements WS, vidée par l'UI. Bornée : une UI à l'arrêt
/// ne fait pas grossir la mémoire.
#[derive(Clone, Default)]
pub struct AlertQueue(Arc<std::sync::Mutex<std::collections::VecDeque<Alert>>>);

impl AlertQueue {
    const CAP: usize = 50;
    pub fn push(&self, a: Alert) {
        let mut q = self.0.lock().unwrap();
        if q.len() == Self::CAP {
            q.pop_front();
        }
        q.push_back(a);
    }
    pub fn drain(&self) -> Vec<Alert> {
        self.0.lock().unwrap().drain(..).collect()
    }
    pub fn clear(&self) {
        self.0.lock().unwrap().clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(n: u64) -> Snowflake {
        Snowflake::parse(&n.to_string()).unwrap()
    }
    fn w(
        space: &str,
        ch: Option<&str>,
        level: Option<NotificationLevel>,
        muted: bool,
        until: Option<i64>,
        at: i64,
    ) -> NotificationSettingWire {
        NotificationSettingWire {
            space_id: space.into(),
            channel_id: ch.map(Into::into),
            level,
            muted,
            muted_until: until,
            suppress_everyone: false,
            suppress_roles: false,
            updated_at: at,
        }
    }

    #[test]
    fn policy_inheritance_default_space_channel() {
        let st = NotificationStore::new();
        assert_eq!(st.policy(s(1), s(10), 0), ChannelPolicy::default());
        st.apply(&w("1", None, Some(NotificationLevel::All), false, None, 1));
        assert_eq!(st.policy(s(1), s(10), 0).level, NotificationLevel::All);
        st.apply(&w(
            "1",
            Some("10"),
            Some(NotificationLevel::Nothing),
            false,
            None,
            1,
        ));
        assert_eq!(st.policy(s(1), s(10), 0).level, NotificationLevel::Nothing);
        assert_eq!(
            st.policy(s(1), s(11), 0).level,
            NotificationLevel::All,
            "autre canal : hérite"
        );
    }
    #[test]
    fn mutes_timed_indefinite_and_space_wide() {
        let st = NotificationStore::new();
        st.apply(&w("1", Some("10"), None, true, Some(1000), 1));
        assert!(st.policy(s(1), s(10), 999).muted);
        assert!(!st.policy(s(1), s(10), 1000).muted, "terminée à mutedUntil");
        st.apply(&w("1", None, None, true, None, 1));
        assert!(st.policy(s(1), s(10), 5000).muted && st.policy(s(1), s(99), 5000).muted);
    }
    #[test]
    fn suppress_flags_come_from_the_space_only() {
        let st = NotificationStore::new();
        let mut sp = w("1", None, None, false, None, 1);
        sp.suppress_everyone = true;
        st.apply(&sp);
        let p = st.policy(s(1), s(10), 0);
        assert!(p.suppress_everyone && !p.suppress_roles);
    }
    #[test]
    fn last_write_wins_and_blank_setting_deletes() {
        let st = NotificationStore::new();
        assert!(st.apply(&w(
            "1",
            Some("10"),
            Some(NotificationLevel::All),
            false,
            None,
            5
        )));
        assert!(
            !st.apply(&w(
                "1",
                Some("10"),
                Some(NotificationLevel::Nothing),
                false,
                None,
                4
            )),
            "plus ancien"
        );
        assert!(
            !st.apply(&w(
                "1",
                Some("10"),
                Some(NotificationLevel::Nothing),
                false,
                None,
                5
            )),
            "égal"
        );
        assert_eq!(
            st.channel(s(10)).unwrap().level,
            Some(NotificationLevel::All)
        );
        assert!(
            st.apply(&w("1", Some("10"), None, false, None, 6)),
            "sans choix : supprimé"
        );
        assert!(st.channel(s(10)).is_none());
        assert!(
            !st.apply(&w("x", None, None, true, None, 1)),
            "identifiant invalide"
        );
    }
    #[test]
    fn replace_resets_everything() {
        let st = NotificationStore::new();
        st.apply(&w("1", None, Some(NotificationLevel::All), false, None, 1));
        st.replace(&[w(
            "2",
            None,
            Some(NotificationLevel::Nothing),
            false,
            None,
            1,
        )]);
        assert!(st.space(s(1)).is_none() && st.space(s(2)).is_some());
    }

    #[test]
    fn mention_scanner_ignores_code_and_roles_and_other_ids() {
        assert!(mentions_user("salut <@42> !", "42"));
        assert!(mentions_user("<@a-b_1>", "a-b_1"));
        assert!(!mentions_user("salut <@421>", "42"));
        assert!(!mentions_user("<@&42>", "42"), "jeton de rôle");
        assert!(!mentions_user("`<@42>`", "42"), "code en ligne");
        assert!(!mentions_user("```\n<@42>\n```", "42"), "bloc de code");
        assert!(mentions_user("`code` puis <@42>", "42"));
        assert!(mentions_user("``` non fermé <@42>", "42"));
        assert!(!mentions_user("<@42", "42"));
        assert!(!mentions_user("", "42"));
        assert!(
            mentions_user("é à ü <@42> — 日本語", "42"),
            "texte non ASCII"
        );
        assert!(!mentions_user("日本語 `<@42>` é", "42"));
    }

    fn input(level: NotificationLevel, mentions: MessageMentions) -> MessageAlertInput {
        MessageAlertInput {
            authored_by_self: false,
            is_dm: false,
            all_channels: false,
            policy: ChannelPolicy {
                level,
                ..Default::default()
            },
            mentions,
        }
    }
    const NONE: MessageMentions = MessageMentions {
        direct: false,
        everyone: false,
        role: false,
    };
    #[test]
    fn alert_table() {
        use NotificationLevel::*;
        let direct = MessageMentions {
            direct: true,
            ..NONE
        };
        let every = MessageMentions {
            everyone: true,
            ..NONE
        };
        let role = MessageMentions { role: true, ..NONE };
        assert!(is_message_alert(&input(All, NONE)));
        assert!(!is_message_alert(&input(Mentions, NONE)));
        assert!(is_message_alert(&input(Mentions, direct)));
        assert!(
            is_message_alert(&input(Mentions, every)) && is_message_alert(&input(Mentions, role))
        );
        assert!(
            !is_message_alert(&input(Nothing, direct)),
            "nothing : mentions comprises"
        );
        let mut i = input(Mentions, every);
        i.policy.suppress_everyone = true;
        assert!(!is_message_alert(&i));
        i.mentions = MessageMentions {
            direct: true,
            ..every
        };
        assert!(
            is_message_alert(&i),
            "une mention directe n'est jamais retenue"
        );
        let mut r = input(Mentions, role);
        r.policy.suppress_roles = true;
        assert!(!is_message_alert(&r));
    }
    #[test]
    fn alert_self_dm_mute_and_all_channels() {
        use NotificationLevel::*;
        let mut i = input(All, NONE);
        i.authored_by_self = true;
        assert!(!is_message_alert(&i));
        let mut dm = input(Nothing, NONE);
        dm.is_dm = true;
        dm.policy.muted = true;
        assert!(is_message_alert(&dm), "un DM alerte malgré tout réglage");
        let mut m = input(
            All,
            MessageMentions {
                direct: true,
                ..NONE
            },
        );
        m.policy.muted = true;
        assert!(!is_message_alert(&m));
        let mut ac = input(Mentions, NONE);
        ac.all_channels = true;
        assert!(is_message_alert(&ac));
        let mut ac_nothing = input(Nothing, NONE);
        ac_nothing.all_channels = true;
        assert!(
            !is_message_alert(&ac_nothing),
            "ne passe pas outre `nothing`"
        );
        let mut ac_muted = input(Mentions, NONE);
        ac_muted.all_channels = true;
        ac_muted.policy.muted = true;
        assert!(!is_message_alert(&ac_muted));
    }
    #[test]
    fn dnd_gate() {
        for k in [AlertKind::Message, AlertKind::IncomingCall] {
            assert!(!is_alert_allowed(k, Some(UserStatus::Dnd)));
            for st in [UserStatus::Online, UserStatus::Idle, UserStatus::Offline] {
                assert!(is_alert_allowed(k, Some(st)));
            }
            assert!(is_alert_allowed(k, None));
        }
    }
}
