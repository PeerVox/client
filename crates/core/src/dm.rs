//! Messages privés : conversations ouvertes (1-to-1 et groupes) et conversion des messages.
//! Les messages d'un DM sont rangés dans `MessageStore` sous l'identifiant du DM
//! (`Message::channel_id`) : le serveur numérote espaces, canaux et DM avec le même générateur
//! de snowflakes, les identifiants ne se télescopent pas.
use crate::Message;
use bs_protocol::{DmChannelWire, DmMessageWire, Snowflake, User};
use serde_json::Value;
use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DmMember {
    pub id: Snowflake,
    pub username: String,
    pub display_name: Option<String>,
}

impl DmMember {
    pub fn label(&self) -> &str {
        self.display_name
            .as_deref()
            .filter(|n| !n.is_empty())
            .unwrap_or(&self.username)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DmChannel {
    pub id: Snowflake,
    /// Nom d'un groupe ; `None` pour un 1-to-1 (ou un groupe sans nom).
    pub name: Option<String>,
    /// Groupe : `ownerId` renseigné (invariant serveur : jamais `NULL` sur un groupe).
    pub is_group: bool,
    pub members: Vec<DmMember>,
    /// Date du dernier message, à défaut de création (ms) : sert au tri.
    pub last_activity: i64,
}

impl DmChannel {
    /// Titre affiché : nom du groupe, sinon les autres membres (sans l'utilisateur connecté).
    pub fn title(&self, me: Option<Snowflake>) -> String {
        if let Some(n) = self.name.as_deref().filter(|n| !n.trim().is_empty()) {
            return n.to_owned();
        }
        let others: Vec<&str> = self
            .members
            .iter()
            .filter(|m| Some(m.id) != me)
            .map(DmMember::label)
            .collect();
        if others.is_empty() {
            // Conversation avec soi-même ou membres inconnus.
            self.members
                .first()
                .map(|m| m.label().to_owned())
                .unwrap_or_else(|| format!("DM {}", self.id))
        } else {
            others.join(", ")
        }
    }
}

fn sf(s: &str) -> Option<Snowflake> {
    Snowflake::parse(s).ok()
}

fn member(u: &User) -> Option<DmMember> {
    Some(DmMember {
        id: sf(&u.id)?,
        username: u.username.clone(),
        display_name: u.display_name.clone(),
    })
}

/// `None` si l'identifiant n'est pas numérique. Un membre illisible est ignoré.
pub fn dm_channel_from_wire(w: &DmChannelWire) -> Option<DmChannel> {
    let last = w
        .last_message
        .as_ref()
        .and_then(|m| m.get("createdAt"))
        .and_then(Value::as_i64);
    Some(DmChannel {
        id: sf(&w.id)?,
        name: w.name.clone(),
        is_group: w.owner_id.is_some(),
        members: w.members.iter().filter_map(member).collect(),
        last_activity: last.unwrap_or(w.created_at),
    })
}

/// Variante pour les éléments bruts de `ready.dmChannels`.
pub fn dm_channel_from_value(v: &Value) -> Option<DmChannel> {
    dm_channel_from_wire(&serde_json::from_value(v.clone()).ok()?)
}

pub fn dm_message_from_wire(m: &DmMessageWire) -> Option<Message> {
    Some(Message {
        id: sf(&m.id)?,
        channel_id: sf(&m.dm_channel_id)?,
        user_id: sf(&m.user_id)?,
        content: m.content.clone(),
        created_at: m.created_at,
        edited_at: m.edited_at,
        is_system: m.kind.as_deref() == Some("system"),
        embeds: crate::embed::embeds_from_wire(&m.embeds),
    })
}

#[derive(Clone, Default)]
pub struct DmStore(Arc<RwLock<HashMap<Snowflake, DmChannel>>>);

impl DmStore {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn replace_all(&self, dms: impl IntoIterator<Item = DmChannel>) {
        *self.0.write().unwrap() = dms.into_iter().map(|d| (d.id, d)).collect();
    }
    pub fn upsert(&self, dm: DmChannel) {
        self.0.write().unwrap().insert(dm.id, dm);
    }
    pub fn remove(&self, id: Snowflake) -> bool {
        self.0.write().unwrap().remove(&id).is_some()
    }
    pub fn get(&self, id: Snowflake) -> Option<DmChannel> {
        self.0.read().unwrap().get(&id).cloned()
    }
    pub fn contains(&self, id: Snowflake) -> bool {
        self.0.read().unwrap().contains_key(&id)
    }
    /// Activité la plus récente d'abord (égalité : identifiant décroissant, déterministe).
    pub fn list(&self) -> Vec<DmChannel> {
        let mut v: Vec<_> = self.0.read().unwrap().values().cloned().collect();
        v.sort_by(|a, b| {
            b.last_activity
                .cmp(&a.last_activity)
                .then(b.id.as_u64().cmp(&a.id.as_u64()))
        });
        v
    }
    /// Un message reçu fait remonter la conversation (sans rouvrir un DM inconnu).
    pub fn touch(&self, id: Snowflake, at: i64) {
        if let Some(d) = self.0.write().unwrap().get_mut(&id) {
            d.last_activity = d.last_activity.max(at);
        }
    }
    /// DM 1-to-1 déjà ouvert avec `user` (évite un aller-retour réseau).
    pub fn one_on_one_with(&self, user: Snowflake) -> Option<DmChannel> {
        self.list()
            .into_iter()
            .find(|d| !d.is_group && d.members.iter().any(|m| m.id == user))
    }
    pub fn clear(&self) {
        self.0.write().unwrap().clear();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn sfn(n: u64) -> Snowflake {
        Snowflake::parse(&n.to_string()).unwrap()
    }
    fn wire(v: Value) -> DmChannelWire {
        serde_json::from_value(v).unwrap()
    }
    fn user(id: &str, name: &str) -> Value {
        json!({"id":id,"username":name,"status":"online"})
    }

    #[test]
    fn one_on_one_is_titled_after_the_other_member() {
        let w =
            wire(json!({"id":"3","createdAt":10,"members":[user("1","moi"),user("2","alice")]}));
        let d = dm_channel_from_wire(&w).unwrap();
        assert!(!d.is_group);
        assert_eq!(d.title(Some(sfn(1))), "alice");
        assert_eq!(d.last_activity, 10);
    }

    #[test]
    fn group_uses_its_name_or_lists_the_others() {
        let mut w = json!({"id":"4","ownerId":"1","createdAt":10,"lastMessage":{"createdAt":50},
            "members":[user("1","moi"),user("2","alice"),{"id":"5","username":"bob","displayName":"Bob"}]});
        let d = dm_channel_from_wire(&wire(w.clone())).unwrap();
        assert!(d.is_group);
        assert_eq!(d.last_activity, 50);
        assert_eq!(d.title(Some(sfn(1))), "alice, Bob");
        w["name"] = json!("Équipe");
        assert_eq!(
            dm_channel_from_wire(&wire(w)).unwrap().title(Some(sfn(1))),
            "Équipe"
        );
    }

    #[test]
    fn invalid_id_is_rejected_and_bad_member_skipped() {
        assert!(dm_channel_from_wire(&wire(json!({"id":"x","members":[]}))).is_none());
        let d = dm_channel_from_wire(&wire(
            json!({"id":"3","members":[user("zz","bad"),user("2","alice")]}),
        ))
        .unwrap();
        assert_eq!(d.members.len(), 1);
    }

    #[test]
    fn message_is_keyed_by_the_dm_id() {
        let m: DmMessageWire = serde_json::from_value(json!({
            "id":"9","dmChannelId":"3","userId":"7","content":"hey","createdAt":5,"type":"system"
        }))
        .unwrap();
        let m = dm_message_from_wire(&m).unwrap();
        assert_eq!((m.id, m.channel_id, m.user_id), (sfn(9), sfn(3), sfn(7)));
        assert!(m.is_system);
        assert_eq!(m.content.as_deref(), Some("hey"));
    }

    #[test]
    fn store_sorts_by_activity_and_touch_only_moves_forward() {
        let st = DmStore::new();
        let mk = |id, at| DmChannel {
            id: sfn(id),
            name: None,
            is_group: false,
            members: vec![DmMember {
                id: sfn(id + 100),
                username: format!("u{id}"),
                display_name: None,
            }],
            last_activity: at,
        };
        st.replace_all([mk(1, 10), mk(2, 30), mk(3, 20)]);
        let ids = |st: &DmStore| st.list().iter().map(|d| d.id.as_u64()).collect::<Vec<_>>();
        assert_eq!(ids(&st), [2, 3, 1]);
        st.touch(sfn(1), 99);
        st.touch(sfn(2), 5); // plus ancien : sans effet
        assert_eq!(ids(&st), [1, 2, 3]);
        st.touch(sfn(42), 1); // inconnu : ne crée rien
        assert!(!st.contains(sfn(42)));
        assert_eq!(st.one_on_one_with(sfn(103)).unwrap().id, sfn(3));
        assert!(st.one_on_one_with(sfn(7)).is_none());
        assert!(st.remove(sfn(3)) && !st.remove(sfn(3)));
    }
}
