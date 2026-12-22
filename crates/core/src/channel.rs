use bs_protocol::Snowflake;
use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};

/// `ChannelType = 'text' | 'voice'` (`shared/src/types.ts:282`). Les DM sont
/// un type distinct côté protocole (`DmChannel`, types.ts:595) : hors de ce store.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ChannelKind {
    Text,
    Voice,
}

/// Canal d'espace (`Channel`, `shared/src/types.ts:301-321`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Channel {
    pub id: Snowflake,
    pub space_id: Snowflake,
    pub name: String,
    pub kind: ChannelKind,
    pub position: i32,
    /// `myPermissions` : permissions du viewer sur ce canal, overrides appliqués,
    /// calculées par le serveur. `None` si absent ou illisible (inconnu).
    pub permissions: Option<u64>,
    /// Canal affiché uniquement car un modérateur a déplacé l'utilisateur dedans.
    pub voice_access_only: bool,
}

#[derive(Default)]
struct Inner {
    by_id: HashMap<Snowflake, Channel>,
    by_space: HashMap<Snowflake, Vec<Snowflake>>,
}

#[derive(Clone, Default)]
pub struct ChannelStore(Arc<RwLock<Inner>>);

impl ChannelStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn upsert(&self, ch: Channel) {
        let mut g = self.0.write().unwrap();
        if let Some(old) = g.by_id.get(&ch.id).cloned() {
            unindex(&mut g.by_space, &old);
        }
        g.by_space.entry(ch.space_id).or_default().push(ch.id);
        g.by_id.insert(ch.id, ch);
    }

    pub fn remove(&self, id: Snowflake) -> Option<Channel> {
        let mut g = self.0.write().unwrap();
        let old = g.by_id.remove(&id)?;
        unindex(&mut g.by_space, &old);
        Some(old)
    }

    pub fn get(&self, id: Snowflake) -> Option<Channel> {
        self.0.read().unwrap().by_id.get(&id).cloned()
    }

    pub fn contains(&self, id: Snowflake) -> bool {
        self.0.read().unwrap().by_id.contains_key(&id)
    }

    pub fn list(&self) -> Vec<Channel> {
        let mut v: Vec<_> = self.0.read().unwrap().by_id.values().cloned().collect();
        v.sort_by_key(|c| c.id);
        v
    }

    /// Canaux d'un espace, triés par `position` puis id.
    pub fn list_by_space(&self, space_id: Snowflake) -> Vec<Channel> {
        let g = self.0.read().unwrap();
        let mut v: Vec<_> = g
            .by_space
            .get(&space_id)
            .into_iter()
            .flatten()
            .filter_map(|id| g.by_id.get(id).cloned())
            .collect();
        v.sort_by_key(|c| (c.position, c.id));
        v
    }

    pub fn clear(&self) {
        *self.0.write().unwrap() = Inner::default();
    }
}

fn unindex(idx: &mut HashMap<Snowflake, Vec<Snowflake>>, old: &Channel) {
    if let Some(ids) = idx.get_mut(&old.space_id) {
        ids.retain(|i| *i != old.id);
        if ids.is_empty() {
            idx.remove(&old.space_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sf(n: u64) -> Snowflake {
        Snowflake::parse(&n.to_string()).unwrap()
    }
    fn ch(id: u64, space: u64, pos: i32) -> Channel {
        Channel {
            id: sf(id),
            space_id: sf(space),
            name: format!("c{id}"),
            kind: ChannelKind::Text,
            position: pos,
            permissions: None,
            voice_access_only: false,
        }
    }

    #[test]
    fn get_contains_list() {
        let s = ChannelStore::new();
        assert!(!s.contains(sf(1)));
        s.upsert(ch(10, 1, 0));
        s.upsert(ch(9, 2, 0));
        assert!(s.contains(sf(10)));
        assert_eq!(s.get(sf(9)).unwrap().space_id, sf(2));
        assert_eq!(
            s.list().iter().map(|c| c.id.as_u64()).collect::<Vec<_>>(),
            [9, 10]
        );
    }

    #[test]
    fn list_by_space_sorted_and_reindexed() {
        let s = ChannelStore::new();
        s.upsert(ch(3, 1, 2));
        s.upsert(ch(4, 1, 1));
        s.upsert(ch(5, 2, 0));
        let ids: Vec<_> = s
            .list_by_space(sf(1))
            .iter()
            .map(|c| c.id.as_u64())
            .collect();
        assert_eq!(ids, [4, 3]);
        s.upsert(ch(4, 2, 1)); // déplacé vers l'espace 2
        assert_eq!(s.list_by_space(sf(1)).len(), 1);
        assert_eq!(s.list_by_space(sf(2)).len(), 2);
        s.remove(sf(5));
        assert_eq!(s.list_by_space(sf(2)).len(), 1);
        assert!(s.list_by_space(sf(99)).is_empty());
    }
}
