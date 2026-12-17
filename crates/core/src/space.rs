use bs_protocol::Snowflake;
use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};

/// Espace (serveur). Champs issus de `Space` (`shared/src/types.ts:126-144`).
/// Pas de type ni de permissions ici : elles sont portées par les canaux.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Space {
    pub id: Snowflake,
    pub name: String,
    pub owner_id: Snowflake,
    /// Millisecondes depuis l'époque Unix.
    pub created_at: i64,
}

#[derive(Default)]
struct Inner {
    by_id: HashMap<Snowflake, Space>,
    by_name: HashMap<String, Vec<Snowflake>>,
}

/// Store thread-safe ; `clone()` partage l'état.
#[derive(Clone, Default)]
pub struct SpaceStore(Arc<RwLock<Inner>>);

impl SpaceStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Insère ou remplace (garde l'index par nom cohérent).
    pub fn upsert(&self, space: Space) {
        let mut g = self.0.write().unwrap();
        if let Some(old) = g.by_id.get(&space.id).cloned() {
            unindex(&mut g.by_name, &old);
        }
        g.by_name
            .entry(space.name.clone())
            .or_default()
            .push(space.id);
        g.by_id.insert(space.id, space);
    }

    pub fn remove(&self, id: Snowflake) -> Option<Space> {
        let mut g = self.0.write().unwrap();
        let old = g.by_id.remove(&id)?;
        unindex(&mut g.by_name, &old);
        Some(old)
    }

    pub fn get(&self, id: Snowflake) -> Option<Space> {
        self.0.read().unwrap().by_id.get(&id).cloned()
    }

    pub fn contains(&self, id: Snowflake) -> bool {
        self.0.read().unwrap().by_id.contains_key(&id)
    }

    /// Tous les espaces, triés par id (ordre numérique).
    pub fn list(&self) -> Vec<Space> {
        let mut v: Vec<_> = self.0.read().unwrap().by_id.values().cloned().collect();
        v.sort_by_key(|s| s.id);
        v
    }

    /// Espaces portant ce nom exact (les noms ne sont pas uniques), triés par id.
    pub fn find_by_name(&self, name: &str) -> Vec<Space> {
        let g = self.0.read().unwrap();
        let mut v: Vec<_> = g
            .by_name
            .get(name)
            .into_iter()
            .flatten()
            .filter_map(|id| g.by_id.get(id).cloned())
            .collect();
        v.sort_by_key(|s| s.id);
        v
    }

    pub fn clear(&self) {
        *self.0.write().unwrap() = Inner::default();
    }
}

fn unindex(idx: &mut HashMap<String, Vec<Snowflake>>, old: &Space) {
    if let Some(ids) = idx.get_mut(&old.name) {
        ids.retain(|i| *i != old.id);
        if ids.is_empty() {
            idx.remove(&old.name);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sp(id: u64, name: &str) -> Space {
        Space {
            id: Snowflake::parse(&id.to_string()).unwrap(),
            name: name.into(),
            owner_id: Snowflake::parse("1").unwrap(),
            created_at: 0,
        }
    }
    fn sf(n: u64) -> Snowflake {
        Snowflake::parse(&n.to_string()).unwrap()
    }

    #[test]
    fn get_contains_list() {
        let s = SpaceStore::new();
        assert!(!s.contains(sf(2)) && s.get(sf(2)).is_none());
        s.upsert(sp(10, "b"));
        s.upsert(sp(9, "a"));
        assert!(s.contains(sf(9)));
        assert_eq!(s.get(sf(10)).unwrap().name, "b");
        let ids: Vec<_> = s.list().iter().map(|x| x.id.as_u64()).collect();
        assert_eq!(ids, [9, 10]); // ordre numérique, pas lexicographique
    }

    #[test]
    fn name_index_follows_rename_and_remove() {
        let s = SpaceStore::new();
        s.upsert(sp(1, "x"));
        s.upsert(sp(2, "x"));
        assert_eq!(s.find_by_name("x").len(), 2);
        s.upsert(sp(1, "y"));
        assert_eq!(s.find_by_name("x").len(), 1);
        assert_eq!(s.find_by_name("y").len(), 1);
        s.remove(sf(2));
        assert!(s.find_by_name("x").is_empty());
    }

    #[test]
    fn clone_shares_state() {
        let s = SpaceStore::new();
        let t = s.clone();
        s.upsert(sp(1, "a"));
        assert!(t.contains(sf(1)));
        t.clear();
        assert!(s.list().is_empty());
    }
}
