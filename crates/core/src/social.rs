//! Amis et demandes d'amitié en attente. Chargés par REST (`/api/social/friends`,
//! `/api/social/requests` : le `ready` ne les contient pas) puis tenus à jour par les
//! événements `friend_*`.
use bs_protocol::{FriendRequestWire, FriendWire, Relationship, Snowflake};
use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Friend {
    pub id: Snowflake,
    pub username: String,
    pub display_name: Option<String>,
    pub status: String,
    pub added_at: i64,
    pub home_instance: Option<String>,
}

/// Demande en attente, vue depuis l'utilisateur connecté.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingRequest {
    pub id: Snowflake,
    /// L'autre partie (destinataire si `outgoing`, expéditeur sinon).
    pub other_id: Snowflake,
    pub other_username: Option<String>,
    pub outgoing: bool,
    pub created_at: i64,
}

#[derive(Default)]
struct Inner {
    me: Option<Snowflake>,
    friends: HashMap<Snowflake, Friend>,
    requests: HashMap<Snowflake, PendingRequest>,
}

#[derive(Clone, Default)]
pub struct SocialStore(Arc<RwLock<Inner>>);

fn sf(s: &str) -> Option<Snowflake> {
    Snowflake::parse(s).ok()
}
pub fn friend_from_wire(w: &FriendWire) -> Option<Friend> {
    Some(Friend {
        id: sf(&w.user.id)?,
        username: w.user.username.clone(),
        display_name: w.user.display_name.clone(),
        status: w.user.status.clone(),
        added_at: w.added_at,
        home_instance: w.user.home_instance.clone(),
    })
}

impl SocialStore {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn me(&self) -> Option<Snowflake> {
        self.0.read().unwrap().me
    }
    pub fn set_me(&self, me: Option<Snowflake>) {
        self.0.write().unwrap().me = me;
    }
    pub fn clear(&self) {
        let mut g = self.0.write().unwrap();
        g.friends.clear();
        g.requests.clear();
    }
    /// Remplace la liste (chargement REST) ; entrées invalides ignorées, retourne leur nombre.
    pub fn replace_friends(&self, friends: &[FriendWire]) -> usize {
        let mut g = self.0.write().unwrap();
        g.friends.clear();
        let mut skipped = 0;
        for w in friends {
            match friend_from_wire(w) {
                Some(f) => {
                    g.friends.insert(f.id, f);
                }
                None => skipped += 1,
            }
        }
        skipped
    }
    pub fn replace_requests(&self, requests: &[FriendRequestWire]) -> usize {
        self.0.write().unwrap().requests.clear();
        requests.iter().filter(|r| !self.upsert_request(r)).count()
    }
    /// Seules les demandes `pending` sont conservées. `false` si invalide ou non en attente.
    pub fn upsert_request(&self, w: &FriendRequestWire) -> bool {
        let (Some(id), Some(from), Some(to)) = (sf(&w.id), sf(&w.from_id), sf(&w.to_id)) else {
            return false;
        };
        if !w.status.is_empty() && w.status != "pending" {
            return false;
        }
        let mut g = self.0.write().unwrap();
        let outgoing = g.me == Some(from);
        g.requests.insert(
            id,
            PendingRequest {
                id,
                other_id: if outgoing { to } else { from },
                other_username: w.user.as_ref().map(|u| u.username.clone()),
                outgoing,
                created_at: w.created_at,
            },
        );
        true
    }
    pub fn remove_request(&self, id: Snowflake) -> bool {
        self.0.write().unwrap().requests.remove(&id).is_some()
    }
    pub fn upsert_friend(&self, f: Friend) {
        self.0.write().unwrap().friends.insert(f.id, f);
    }
    pub fn remove_friend(&self, id: Snowflake) -> bool {
        self.0.write().unwrap().friends.remove(&id).is_some()
    }
    /// Amis triés par pseudo (insensible à la casse).
    pub fn friends(&self) -> Vec<Friend> {
        let mut v: Vec<_> = self.0.read().unwrap().friends.values().cloned().collect();
        v.sort_by_key(|f| (f.username.to_lowercase(), f.id));
        v
    }
    /// Demandes triées de la plus récente à la plus ancienne.
    pub fn requests(&self) -> Vec<PendingRequest> {
        let mut v: Vec<_> = self.0.read().unwrap().requests.values().cloned().collect();
        v.sort_by_key(|r| std::cmp::Reverse((r.created_at, r.id)));
        v
    }
    pub fn is_friend(&self, id: Snowflake) -> bool {
        self.0.read().unwrap().friends.contains_key(&id)
    }
    pub fn request(&self, id: Snowflake) -> Option<PendingRequest> {
        self.0.read().unwrap().requests.get(&id).cloned()
    }
    /// Lien avec `user` (même sémantique que `DiscoverUser.relationship`).
    pub fn relationship(&self, user: Snowflake) -> Relationship {
        let g = self.0.read().unwrap();
        if g.friends.contains_key(&user) {
            return Relationship::Friends;
        }
        match g.requests.values().find(|r| r.other_id == user) {
            Some(r) if r.outgoing => Relationship::OutboundPending,
            Some(_) => Relationship::InboundPending,
            None => Relationship::None,
        }
    }
    /// Garde-fou de confort avant `POST /api/social/requests` (le serveur reste l'autorité).
    pub fn can_request(&self, user: Snowflake) -> bool {
        self.0.read().unwrap().me != Some(user) && self.relationship(user) == Relationship::None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn s(n: u64) -> Snowflake {
        Snowflake::parse(&n.to_string()).unwrap()
    }
    fn fw(id: &str, name: &str, added: i64) -> FriendWire {
        serde_json::from_value(
            serde_json::json!({"id":id,"username":name,"status":"online","addedAt":added}),
        )
        .unwrap()
    }
    fn rw(id: &str, from: &str, to: &str, status: &str) -> FriendRequestWire {
        serde_json::from_value(serde_json::json!({"id":id,"fromId":from,"toId":to,"status":status,"createdAt":id.parse::<i64>().unwrap_or(0),"user":{"id":"1","username":"u","status":"offline"}})).unwrap()
    }

    #[test]
    fn friends_replace_sort_and_skip_invalid() {
        let st = SocialStore::new();
        assert_eq!(
            st.replace_friends(&[fw("3", "Zed", 1), fw("2", "alice", 2), fw("x", "bad", 3)]),
            1
        );
        let names: Vec<_> = st.friends().into_iter().map(|f| f.username).collect();
        assert_eq!(names, ["alice", "Zed"]);
        assert!(st.is_friend(s(3)));
        assert!(st.remove_friend(s(3)) && !st.remove_friend(s(3)));
    }
    #[test]
    fn requests_direction_depends_on_me() {
        let st = SocialStore::new();
        st.set_me(Some(s(1)));
        assert_eq!(
            st.replace_requests(&[rw("10", "1", "2", "pending"), rw("11", "3", "1", "pending")]),
            0
        );
        let out = st.request(s(10)).unwrap();
        assert!(out.outgoing && out.other_id == s(2));
        let inc = st.request(s(11)).unwrap();
        assert!(!inc.outgoing && inc.other_id == s(3));
        assert_eq!(st.requests()[0].id, s(11), "plus récente d'abord");
    }
    #[test]
    fn non_pending_and_invalid_requests_are_refused() {
        let st = SocialStore::new();
        assert!(!st.upsert_request(&rw("10", "1", "2", "accepted")));
        assert!(!st.upsert_request(&rw("x", "1", "2", "pending")));
        assert!(st.requests().is_empty());
    }
    #[test]
    fn relationship_and_can_request() {
        let st = SocialStore::new();
        st.set_me(Some(s(1)));
        st.replace_friends(&[fw("2", "b", 1)]);
        st.replace_requests(&[rw("10", "1", "3", "pending"), rw("11", "4", "1", "pending")]);
        assert_eq!(st.relationship(s(2)), Relationship::Friends);
        assert_eq!(st.relationship(s(3)), Relationship::OutboundPending);
        assert_eq!(st.relationship(s(4)), Relationship::InboundPending);
        assert_eq!(st.relationship(s(5)), Relationship::None);
        assert!(st.can_request(s(5)));
        assert!(
            !st.can_request(s(2))
                && !st.can_request(s(3))
                && !st.can_request(s(4))
                && !st.can_request(s(1))
        );
    }
}
