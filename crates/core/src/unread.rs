use bs_protocol::Snowflake;
use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};

/// Compteurs de non-lus par canal, tels que comptés par le serveur
/// (`ready.unreadCounts`, `channel_unread_count` ; plafond serveur 100).
#[derive(Clone, Default)]
pub struct UnreadStore(Arc<RwLock<HashMap<Snowflake, u32>>>);

impl UnreadStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Remplace tout (snapshot `ready`).
    pub fn replace(&self, counts: impl IntoIterator<Item = (Snowflake, u32)>) {
        let mut g = self.0.write().unwrap();
        g.clear();
        g.extend(counts.into_iter().filter(|(_, n)| *n > 0));
    }

    /// Met à jour les canaux listés (les autres restent inchangés).
    pub fn merge(&self, counts: impl IntoIterator<Item = (Snowflake, u32)>) {
        let mut g = self.0.write().unwrap();
        for (c, n) in counts {
            if n == 0 {
                g.remove(&c);
            } else {
                g.insert(c, n);
            }
        }
    }

    pub fn clear_channel(&self, channel: Snowflake) {
        self.0.write().unwrap().remove(&channel);
    }

    pub fn count(&self, channel: Snowflake) -> u32 {
        self.0.read().unwrap().get(&channel).copied().unwrap_or(0)
    }

    pub fn is_unread(&self, channel: Snowflake) -> bool {
        self.count(channel) > 0
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sf(n: u64) -> Snowflake {
        Snowflake::parse(&n.to_string()).unwrap()
    }
    #[test]
    fn replace_merge_clear() {
        let u = UnreadStore::new();
        u.replace([(sf(1), 3), (sf(2), 0)]);
        assert_eq!((u.count(sf(1)), u.is_unread(sf(2))), (3, false));
        u.merge([(sf(2), 5), (sf(1), 0)]);
        assert_eq!((u.count(sf(1)), u.count(sf(2))), (0, 5));
        u.clear_channel(sf(2));
        assert!(!u.is_unread(sf(2)));
        u.replace([(sf(9), 1)]); // snapshot : remplace
        assert!(u.is_unread(sf(9)));
    }
}
