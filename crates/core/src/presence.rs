//! Présence : dernier statut connu par utilisateur, tenu par `ready` (soi-même) et par les
//! `presence_update` du serveur. Le serveur ne fournit ni « dernière connexion » ni route
//! de lecture : la présence n'arrive que par événements (et dans les profils déjà chargés).
use bs_protocol::{Snowflake, UserStatus};
use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PresenceStatus {
    pub user_id: Snowflake,
    pub status: UserStatus,
}

#[derive(Clone, Default)]
pub struct PresenceStore(Arc<RwLock<HashMap<Snowflake, UserStatus>>>);

impl PresenceStore {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn clear(&self) {
        self.0.write().unwrap().clear();
    }
    /// `true` si le statut a changé (`offline` est la valeur par défaut : il n'est pas stocké).
    pub fn set(&self, user: Snowflake, status: UserStatus) -> bool {
        let mut g = self.0.write().unwrap();
        let old = g.get(&user).copied().unwrap_or_default();
        if status == UserStatus::Offline {
            g.remove(&user);
        } else {
            g.insert(user, status);
        }
        old != status
    }
    pub fn status(&self, user: Snowflake) -> UserStatus {
        self.0
            .read()
            .unwrap()
            .get(&user)
            .copied()
            .unwrap_or_default()
    }
    pub fn get(&self, user: Snowflake) -> PresenceStatus {
        PresenceStatus {
            user_id: user,
            status: self.status(user),
        }
    }
    /// Utilisateurs actuellement en ligne (`online`, `idle` ou `dnd`), triés par ID.
    pub fn connected(&self) -> Vec<PresenceStatus> {
        let mut v: Vec<_> = self
            .0
            .read()
            .unwrap()
            .iter()
            .map(|(&user_id, &status)| PresenceStatus { user_id, status })
            .collect();
        v.sort_by_key(|p| p.user_id);
        v
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(n: u64) -> Snowflake {
        Snowflake::parse(&n.to_string()).unwrap()
    }
    #[test]
    fn default_is_offline_and_set_reports_changes() {
        let p = PresenceStore::new();
        assert_eq!(p.status(s(1)), UserStatus::Offline);
        assert!(p.set(s(1), UserStatus::Online));
        assert!(!p.set(s(1), UserStatus::Online));
        assert!(p.set(s(1), UserStatus::Dnd));
        assert!(p.set(s(1), UserStatus::Offline));
        assert!(!p.set(s(1), UserStatus::Offline));
        assert!(p.connected().is_empty());
    }
    #[test]
    fn connected_lists_non_offline_sorted() {
        let p = PresenceStore::new();
        p.set(s(9), UserStatus::Idle);
        p.set(s(2), UserStatus::Online);
        p.set(s(5), UserStatus::Offline);
        assert_eq!(
            p.connected(),
            [
                PresenceStatus {
                    user_id: s(2),
                    status: UserStatus::Online
                },
                PresenceStatus {
                    user_id: s(9),
                    status: UserStatus::Idle
                }
            ]
        );
        assert_eq!(p.get(s(9)).status, UserStatus::Idle);
    }
}
