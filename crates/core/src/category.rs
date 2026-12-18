//! Catégories de canaux d'un espace (regroupement d'affichage de la barre latérale).
//! Séparées de `Channel` : le rattachement canal → catégorie vient de la même réponse serveur
//! mais ne change rien aux permissions ni à l'historique.
use bs_protocol::Snowflake;
use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Category {
    pub id: Snowflake,
    pub space_id: Snowflake,
    pub name: String,
    pub position: i32,
}

#[derive(Default)]
struct Inner {
    by_space: HashMap<Snowflake, Vec<Category>>,
    of_channel: HashMap<Snowflake, Snowflake>,
}

#[derive(Clone, Default)]
pub struct CategoryStore(Arc<RwLock<Inner>>);

impl CategoryStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Remplace les catégories d'un espace et le rattachement de ses canaux
    /// (`channels` : canal, catégorie éventuelle ; une catégorie inconnue vaut « aucune »).
    pub fn replace_space(
        &self,
        space: Snowflake,
        mut categories: Vec<Category>,
        channels: impl IntoIterator<Item = (Snowflake, Option<Snowflake>)>,
    ) {
        categories.sort_by_key(|c| (c.position, c.id.as_u64()));
        let mut g = self.0.write().unwrap();
        let old: Vec<_> = g
            .by_space
            .get(&space)
            .map(|v| v.iter().map(|c| c.id).collect())
            .unwrap_or_default();
        g.of_channel.retain(|_, cat| !old.contains(cat));
        for (ch, cat) in channels {
            if let Some(cat) = cat.filter(|c| categories.iter().any(|x| x.id == *c)) {
                g.of_channel.insert(ch, cat);
            } else {
                g.of_channel.remove(&ch);
            }
        }
        g.by_space.insert(space, categories);
    }

    /// Catégories d'un espace, dans l'ordre d'affichage.
    pub fn list_by_space(&self, space: Snowflake) -> Vec<Category> {
        self.0
            .read()
            .unwrap()
            .by_space
            .get(&space)
            .cloned()
            .unwrap_or_default()
    }

    pub fn category_of(&self, channel: Snowflake) -> Option<Snowflake> {
        self.0.read().unwrap().of_channel.get(&channel).copied()
    }

    pub fn clear(&self) {
        *self.0.write().unwrap() = Inner::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(n: u64) -> Snowflake {
        Snowflake::parse(&n.to_string()).unwrap()
    }
    fn cat(id: u64, pos: i32) -> Category {
        Category {
            id: s(id),
            space_id: s(1),
            name: format!("c{id}"),
            position: pos,
        }
    }

    #[test]
    fn categories_are_ordered_and_channels_attached() {
        let st = CategoryStore::new();
        st.replace_space(
            s(1),
            vec![cat(7, 2), cat(5, 1)],
            [(s(10), Some(s(5))), (s(11), None), (s(12), Some(s(7)))],
        );
        let ids: Vec<_> = st
            .list_by_space(s(1))
            .iter()
            .map(|c| c.id.as_u64())
            .collect();
        assert_eq!(ids, [5, 7]);
        assert_eq!(st.category_of(s(10)), Some(s(5)));
        assert_eq!(st.category_of(s(11)), None);
        assert_eq!(st.category_of(s(12)), Some(s(7)));
        assert!(st.list_by_space(s(2)).is_empty());
    }

    #[test]
    fn replacing_forgets_old_attachments_and_ignores_unknown_categories() {
        let st = CategoryStore::new();
        st.replace_space(s(1), vec![cat(5, 0)], [(s(10), Some(s(5)))]);
        st.replace_space(
            s(1),
            vec![cat(6, 0)],
            [(s(10), Some(s(5))), (s(11), Some(s(6)))],
        );
        assert_eq!(st.category_of(s(10)), None, "catégorie 5 supprimée");
        assert_eq!(st.category_of(s(11)), Some(s(6)));
        st.clear();
        assert!(st.list_by_space(s(1)).is_empty() && st.category_of(s(11)).is_none());
    }
}
