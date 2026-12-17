use bs_protocol::Snowflake;
use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};

/// Message (`Message`, `shared/src/types.ts:470-489`). L'auteur est référencé
/// par `user_id` (le serveur envoie `user` à part dans `MessageWithUser`).
/// Horodatages en ms Unix (`createdAt`, `editedAt`), pas de dépendance chrono.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Message {
    pub id: Snowflake,
    pub channel_id: Snowflake,
    pub user_id: Snowflake,
    /// `content: string | null` côté serveur.
    pub content: Option<String>,
    pub created_at: i64,
    pub edited_at: Option<i64>,
    /// `type == 'system'` : ligne écrite par l'instance (poke…), non éditable.
    pub is_system: bool,
    /// Aperçus de liens résolus par le serveur (jamais saisis par le client).
    pub embeds: Vec<crate::embed::Embed>,
}

#[derive(Default)]
struct Inner {
    by_id: HashMap<Snowflake, Message>,
    by_channel: HashMap<Snowflake, Vec<Snowflake>>,
}

#[derive(Clone, Default)]
pub struct MessageStore(Arc<RwLock<Inner>>);

impl MessageStore {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn upsert(&self, m: Message) {
        let mut g = self.0.write().unwrap();
        if let Some(old) = g.by_id.get(&m.id).cloned() {
            unindex(&mut g.by_channel, &old);
        }
        g.by_channel.entry(m.channel_id).or_default().push(m.id);
        g.by_id.insert(m.id, m);
    }

    /// Remplace les embeds d'un message du canal `channel` ; `false` si le message est
    /// inconnu, d'un autre canal, ou si rien ne change.
    pub fn set_embeds(
        &self,
        id: Snowflake,
        channel: Snowflake,
        embeds: Vec<crate::embed::Embed>,
    ) -> bool {
        let mut g = self.0.write().unwrap();
        match g.by_id.get_mut(&id) {
            Some(m) if m.channel_id == channel && m.embeds != embeds => {
                m.embeds = embeds;
                true
            }
            _ => false,
        }
    }

    pub fn remove(&self, id: Snowflake) -> Option<Message> {
        let mut g = self.0.write().unwrap();
        let old = g.by_id.remove(&id)?;
        unindex(&mut g.by_channel, &old);
        Some(old)
    }

    /// Remplace tous les messages d'un canal (fenêtre `around` : l'historique chargé jusque-là
    /// n'est plus contigu avec elle).
    pub fn replace_channel(&self, channel: Snowflake, msgs: impl IntoIterator<Item = Message>) {
        let old: Vec<_> = self
            .list_by_channel(channel)
            .into_iter()
            .map(|m| m.id)
            .collect();
        for id in old {
            self.remove(id);
        }
        for m in msgs {
            self.upsert(m);
        }
    }

    pub fn get(&self, id: Snowflake) -> Option<Message> {
        self.0.read().unwrap().by_id.get(&id).cloned()
    }

    pub fn contains(&self, id: Snowflake) -> bool {
        self.0.read().unwrap().by_id.contains_key(&id)
    }

    pub fn list(&self) -> Vec<Message> {
        let mut v: Vec<_> = self.0.read().unwrap().by_id.values().cloned().collect();
        v.sort_by_key(|m| m.id);
        v
    }

    /// Messages d'un canal, du plus ancien au plus récent (id numérique).
    pub fn list_by_channel(&self, channel_id: Snowflake) -> Vec<Message> {
        let g = self.0.read().unwrap();
        let mut v: Vec<_> = g
            .by_channel
            .get(&channel_id)
            .into_iter()
            .flatten()
            .filter_map(|id| g.by_id.get(id).cloned())
            .collect();
        v.sort_by_key(|m| m.id);
        v
    }

    /// Plus petit id du canal (curseur `before` de la pagination arrière).
    pub fn oldest_id(&self, channel_id: Snowflake) -> Option<Snowflake> {
        let g = self.0.read().unwrap();
        g.by_channel.get(&channel_id)?.iter().min().copied()
    }

    /// Plus grand id du canal (cible du `channel_ack`).
    pub fn latest_id(&self, channel_id: Snowflake) -> Option<Snowflake> {
        let g = self.0.read().unwrap();
        g.by_channel.get(&channel_id)?.iter().max().copied()
    }

    pub fn clear(&self) {
        *self.0.write().unwrap() = Inner::default();
    }
}

fn unindex(idx: &mut HashMap<Snowflake, Vec<Snowflake>>, old: &Message) {
    if let Some(ids) = idx.get_mut(&old.channel_id) {
        ids.retain(|i| *i != old.id);
        if ids.is_empty() {
            idx.remove(&old.channel_id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn sf(n: u64) -> Snowflake {
        Snowflake::parse(&n.to_string()).unwrap()
    }
    fn msg(id: u64, ch: u64) -> Message {
        Message {
            id: sf(id),
            channel_id: sf(ch),
            user_id: sf(1),
            content: Some(format!("m{id}")),
            created_at: 0,
            edited_at: None,
            is_system: false,
            embeds: vec![],
        }
    }

    #[test]
    fn get_contains_list() {
        let s = MessageStore::new();
        assert!(!s.contains(sf(1)));
        s.upsert(msg(10, 1));
        s.upsert(msg(9, 1));
        assert!(s.contains(sf(9)));
        assert_eq!(s.get(sf(10)).unwrap().content.as_deref(), Some("m10"));
        assert_eq!(
            s.list().iter().map(|m| m.id.as_u64()).collect::<Vec<_>>(),
            [9, 10]
        );
    }

    #[test]
    fn list_by_channel_ordered_and_edit_keeps_index() {
        let s = MessageStore::new();
        s.upsert(msg(10, 1));
        s.upsert(msg(9, 1));
        s.upsert(msg(11, 2));
        let ids: Vec<_> = s
            .list_by_channel(sf(1))
            .iter()
            .map(|m| m.id.as_u64())
            .collect();
        assert_eq!(ids, [9, 10]);
        let mut edited = msg(9, 1);
        edited.edited_at = Some(5);
        s.upsert(edited); // édition : pas de doublon dans l'index
        assert_eq!(s.list_by_channel(sf(1)).len(), 2);
        s.remove(sf(10));
        assert_eq!(s.list_by_channel(sf(1)).len(), 1);
        assert!(s.list_by_channel(sf(3)).is_empty());
        assert_eq!(
            (s.oldest_id(sf(1)), s.latest_id(sf(1))),
            (Some(sf(9)), Some(sf(9)))
        );
        assert_eq!(s.latest_id(sf(3)), None);
    }
}
