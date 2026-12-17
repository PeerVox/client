//! Disposition de la barre latérale des espaces, synchronisée en *last-write-wins*
//! (`spaceStore.ts`, spaces.md « LWW Conflict Resolution »). L'horodatage est celui de
//! l'écriture (ms) ; l'égalité est acceptée (même état, ids résolus par le serveur).
use bs_protocol::{SpaceFolder, SpaceLayoutItem, SpaceLayoutResponse};
use std::sync::{Arc, RwLock};

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SpaceLayout {
    pub items: Vec<SpaceLayoutItem>,
    pub folders: Vec<SpaceFolder>,
    pub updated_at: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LwwOutcome {
    /// L'état entrant a remplacé le local.
    Accepted,
    /// Plus ancien que le local : le local est conservé. Si l'entrant vient d'une instance
    /// (ready), pousser le local vers cette instance pour la faire converger.
    Stale,
}

#[derive(Clone, Default)]
pub struct SpaceLayoutStore(Arc<RwLock<SpaceLayout>>);

impl SpaceLayoutStore {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn get(&self) -> SpaceLayout {
        self.0.read().unwrap().clone()
    }
    pub fn updated_at(&self) -> i64 {
        self.0.read().unwrap().updated_at
    }
    /// État entrant (ready, `space_layout_updated`, réponse de `PUT`). `updated_at` absent = 0.
    pub fn apply(
        &self,
        items: Vec<SpaceLayoutItem>,
        folders: Vec<SpaceFolder>,
        updated_at: Option<i64>,
    ) -> LwwOutcome {
        let ts = updated_at.unwrap_or(0);
        let mut g = self.0.write().unwrap();
        if ts < g.updated_at {
            return LwwOutcome::Stale;
        }
        *g = SpaceLayout {
            items,
            folders,
            updated_at: ts,
        };
        LwwOutcome::Accepted
    }
    pub fn apply_response(&self, r: SpaceLayoutResponse) -> LwwOutcome {
        self.apply(r.items, r.folders, Some(r.updated_at))
    }
    /// Modification locale optimiste, horodatée `now` (ms). Refusée (`false`) si `now` est
    /// antérieur à l'état connu (horloge locale en retard) : elle serait rejetée partout.
    pub fn set_local(
        &self,
        items: Vec<SpaceLayoutItem>,
        folders: Vec<SpaceFolder>,
        now: i64,
    ) -> bool {
        let mut g = self.0.write().unwrap();
        if now < g.updated_at {
            return false;
        }
        *g = SpaceLayout {
            items,
            folders,
            updated_at: now,
        };
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(id: &str) -> SpaceLayoutItem {
        SpaceLayoutItem::Space { id: id.into() }
    }
    #[test]
    fn newer_wins_older_is_stale_equal_accepted() {
        let st = SpaceLayoutStore::new();
        assert_eq!(
            st.apply(vec![s("1")], vec![], Some(10)),
            LwwOutcome::Accepted
        );
        assert_eq!(st.apply(vec![s("2")], vec![], Some(9)), LwwOutcome::Stale);
        assert_eq!(st.get().items, vec![s("1")]);
        assert_eq!(
            st.apply(vec![s("3")], vec![], Some(10)),
            LwwOutcome::Accepted
        );
        assert_eq!(
            st.apply(vec![s("4")], vec![], Some(11)),
            LwwOutcome::Accepted
        );
        assert_eq!(st.updated_at(), 11);
    }
    #[test]
    fn missing_timestamp_counts_as_zero() {
        let st = SpaceLayoutStore::new();
        assert_eq!(st.apply(vec![s("1")], vec![], None), LwwOutcome::Accepted);
        st.set_local(vec![s("2")], vec![], 5);
        assert_eq!(st.apply(vec![s("1")], vec![], None), LwwOutcome::Stale);
        assert_eq!(st.get().items, vec![s("2")]);
    }
    #[test]
    fn local_write_refused_when_clock_behind() {
        let st = SpaceLayoutStore::new();
        st.apply(vec![], vec![], Some(100));
        assert!(!st.set_local(vec![s("1")], vec![], 99));
        assert!(st.set_local(vec![s("1")], vec![], 100));
    }
    #[test]
    fn put_response_resolves_ids_and_stale_answer_wins() {
        let st = SpaceLayoutStore::new();
        st.set_local(
            vec![SpaceLayoutItem::Folder { id: "new:a".into() }],
            vec![],
            5,
        );
        let resolved = |ts| SpaceLayoutResponse {
            items: vec![SpaceLayoutItem::Folder { id: "77".into() }],
            folders: vec![],
            updated_at: ts,
        };
        assert_eq!(st.apply_response(resolved(5)), LwwOutcome::Accepted);
        assert_eq!(
            st.get().items,
            vec![SpaceLayoutItem::Folder { id: "77".into() }]
        );
        // Le serveur avait un état plus récent : sa réponse remplace le local.
        assert_eq!(
            st.apply_response(SpaceLayoutResponse {
                items: vec![s("9")],
                folders: vec![],
                updated_at: 8
            }),
            LwwOutcome::Accepted
        );
        assert_eq!(st.updated_at(), 8);
    }
}
