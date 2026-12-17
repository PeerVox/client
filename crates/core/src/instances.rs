//! Routage par origine (client-federation.md §3, `crossStoreResolvers.ts`).
//! Convention : origine `""` = instance d'accueil, `https://hôte` = instance distante connectée.
//! Aucune route `/api/instances` ni `/api/federations` n'existe : la liste des instances est
//! un état client, synchronisé via le registre `/api/users/@me/federation-registry`, et la
//! « fédération » visible du client se limite aux demandes de pairage (peering).
use crate::origin::Origin;
use bs_protocol::{
    ApprovalRequest, PeeringNotification, PeeringSubscription, RegistryEntry, Snowflake,
};
use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};

/// Identité d'hôte (`homeHostOf`) : minuscule, sans schéma, port ni chemin.
pub fn host_of(s: &str) -> String {
    let s = s.trim();
    let s = s.split_once("://").map_or(s, |(_, r)| r);
    let s = s.split(['/', '?', '#']).next().unwrap_or("");
    let s = s.rsplit_once('@').map_or(s, |(_, h)| h);
    let s = if s.starts_with('[') {
        s
    } else {
        s.split(':').next().unwrap_or("")
    };
    s.to_ascii_lowercase()
}

/// Adresses d'une instance : API HTTP et WebSocket (`/ws`, `https`→`wss`, `http`→`ws`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OriginAwareRouting {
    pub origin: String,
    pub api_url: String,
    pub ws_url: String,
}

impl OriginAwareRouting {
    pub fn new(origin: &str) -> Option<Self> {
        let o = Origin::new(origin).ok()?;
        let api = o.as_str().to_owned();
        let ws = match api.strip_prefix("https://") {
            Some(r) => format!("wss://{r}/ws"),
            None => format!("ws://{}/ws", api.strip_prefix("http://")?),
        };
        Some(Self {
            origin: api.clone(),
            api_url: api,
            ws_url: ws,
        })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum InstanceStatus {
    Connecting,
    Connected,
    #[default]
    Disconnected,
    Unreachable,
    AuthExpired,
}

impl InstanceStatus {
    /// Statut inconnu du registre → `Disconnected` (le plus prudent).
    pub fn parse(s: &str) -> Self {
        match s {
            "connected" => Self::Connected,
            "unreachable" => Self::Unreachable,
            "auth_expired" => Self::AuthExpired,
            _ => Self::Disconnected,
        }
    }
    /// Valeur du registre ; `Connecting` n'est pas persistant.
    pub fn as_registry(self) -> &'static str {
        match self {
            Self::Connected => "connected",
            Self::Unreachable => "unreachable",
            Self::AuthExpired => "auth_expired",
            Self::Connecting | Self::Disconnected => "disconnected",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct InstanceInfo {
    pub origin: String,
    pub label: String,
    pub username: String,
    pub remote_user_id: String,
    pub status: InstanceStatus,
    pub added_at: i64,
    pub last_connected_at: Option<i64>,
    pub disconnected_at: Option<i64>,
    pub error: Option<String>,
}

impl InstanceInfo {
    fn from_entry(e: &RegistryEntry, origin: String) -> Self {
        Self {
            origin,
            label: e.label.clone(),
            username: e.username.clone(),
            remote_user_id: e.remote_user_id.clone(),
            status: InstanceStatus::parse(&e.status),
            added_at: e.added_at,
            last_connected_at: e.last_connected_at,
            disconnected_at: e.disconnected_at,
            error: e.error_message.clone(),
        }
    }
    fn to_entry(&self) -> RegistryEntry {
        RegistryEntry {
            origin: self.origin.clone(),
            label: self.label.clone(),
            username: self.username.clone(),
            remote_user_id: self.remote_user_id.clone(),
            status: self.status.as_registry().to_owned(),
            added_at: self.added_at,
            last_connected_at: self.last_connected_at,
            disconnected_at: self.disconnected_at,
            error_message: self.error.clone(),
        }
    }
}

/// Instances distantes de l'utilisateur, par origine normalisée (jamais `""` : home à part).
#[derive(Clone, Default)]
pub struct InstanceStore(Arc<RwLock<HashMap<String, InstanceInfo>>>);

fn key(origin: &str) -> Option<String> {
    Origin::new(origin).ok().map(|o| o.to_string())
}

impl InstanceStore {
    pub fn new() -> Self {
        Self::default()
    }
    /// Ajoute ou remplace. `false` si l'origine est invalide (vide, non https…) : l'origine
    /// vide désigne l'instance d'accueil et ne s'enregistre jamais ici.
    pub fn upsert(&self, mut info: InstanceInfo) -> bool {
        let Some(k) = key(&info.origin) else {
            return false;
        };
        info.origin = k.clone();
        self.0.write().unwrap().insert(k, info);
        true
    }
    pub fn remove(&self, origin: &str) -> bool {
        key(origin).is_some_and(|k| self.0.write().unwrap().remove(&k).is_some())
    }
    pub fn get(&self, origin: &str) -> Option<InstanceInfo> {
        self.0.read().unwrap().get(&key(origin)?).cloned()
    }
    /// `true` si le statut a changé.
    pub fn set_status(&self, origin: &str, status: InstanceStatus, error: Option<String>) -> bool {
        let Some(k) = key(origin) else { return false };
        let mut g = self.0.write().unwrap();
        let Some(i) = g.get_mut(&k) else { return false };
        let changed = i.status != status || i.error != error;
        i.status = status;
        i.error = error;
        changed
    }
    /// Triée par origine (ordre stable).
    pub fn list(&self) -> Vec<InstanceInfo> {
        let mut v: Vec<_> = self.0.read().unwrap().values().cloned().collect();
        v.sort_by(|a, b| a.origin.cmp(&b.origin));
        v
    }
    /// Origine d'une instance **connectée** dont l'hôte correspond (`resolveOriginFromHostname`).
    pub fn origin_for_host(&self, host: &str) -> Option<String> {
        let h = host_of(host);
        self.list()
            .into_iter()
            .find(|i| i.status == InstanceStatus::Connected && host_of(&i.origin) == h)
            .map(|i| i.origin)
    }
    /// `getApiForOrigin` côté adresses : instances distantes **connectées** uniquement.
    /// `""` → `None` (l'appelant utilise l'instance d'accueil) ; inconnu → `None` (strict).
    pub fn get_api_for_origin(&self, origin: &str) -> Option<OriginAwareRouting> {
        let i = self.get(origin)?;
        if i.status != InstanceStatus::Connected {
            return None;
        }
        OriginAwareRouting::new(&i.origin)
    }
    /// Remplace le contenu par le registre serveur ; les entrées d'origine invalide sont
    /// ignorées (retourne leur nombre).
    pub fn load_registry(&self, entries: &[RegistryEntry]) -> usize {
        let mut map = HashMap::new();
        let mut skipped = 0;
        for e in entries {
            match key(&e.origin) {
                Some(k) => {
                    map.insert(k.clone(), InstanceInfo::from_entry(e, k));
                }
                None => skipped += 1,
            }
        }
        *self.0.write().unwrap() = map;
        skipped
    }
    pub fn registry_entries(&self) -> Vec<RegistryEntry> {
        self.list().iter().map(InstanceInfo::to_entry).collect()
    }
}

/// Verdict d'une observation d'epoch.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EpochVerdict {
    /// Pas de base de confiance : l'epoch observé devient la base (populate-if-null).
    Learned,
    /// Identique à la base.
    Same,
    /// Observation vide (serveur ancien) : ni détection ni apprentissage.
    Unknown,
    /// Nouvelle incarnation déjà signalée : rien de plus à faire.
    AlreadyFlagged,
    /// Différent de la base : instance réinstallée sur le même domaine.
    Reset { dead: String, observed: String },
}

/// Garde d'epoch par origine (`federationReset.ts`). L'epoch est un signal de **détection**,
/// jamais d'autorisation : un reset ne remplace pas la base (aucune re-confiance
/// automatique) ; une même incarnation revue ne re-déclenche rien.
#[derive(Clone, Default)]
pub struct EpochGuard(Arc<RwLock<HashMap<String, EpochState>>>);

#[derive(Default)]
struct EpochState {
    baseline: Option<String>,
    observed_reset: Option<String>,
}

impl EpochGuard {
    pub fn new() -> Self {
        Self::default()
    }
    /// `None` si l'origine est invalide. `Reset` n'est rendu qu'à la première observation
    /// d'une nouvelle incarnation ; les suivantes rendent `AlreadyFlagged`.
    pub fn observe(&self, origin: &str, epoch: Option<&str>) -> Option<EpochVerdict> {
        let k = key(origin)?;
        let Some(e) = epoch.filter(|e| !e.is_empty()) else {
            return Some(EpochVerdict::Unknown);
        };
        let mut g = self.0.write().unwrap();
        let st = g.entry(k).or_default();
        Some(match &st.baseline {
            None => {
                st.baseline = Some(e.to_owned());
                EpochVerdict::Learned
            }
            Some(b) if b == e => EpochVerdict::Same,
            Some(_) if st.observed_reset.as_deref() == Some(e) => EpochVerdict::AlreadyFlagged,
            Some(b) => {
                let dead = b.clone();
                st.observed_reset = Some(e.to_owned());
                EpochVerdict::Reset {
                    dead,
                    observed: e.to_owned(),
                }
            }
        })
    }
    pub fn baseline(&self, origin: &str) -> Option<String> {
        self.0.read().unwrap().get(&key(origin)?)?.baseline.clone()
    }
    /// Re-confiance explicite (action de l'utilisateur) : oublie base et reset observé.
    pub fn forget(&self, origin: &str) {
        if let Some(k) = key(origin) {
            self.0.write().unwrap().remove(&k);
        }
    }
}

/// Clients par origine. `C` est un client API quelconque (`HttpClient`, double de test…).
pub struct OriginRouter<C> {
    home: C,
    remotes: HashMap<String, C>,
}

impl<C> OriginRouter<C> {
    pub fn new(home: C) -> Self {
        Self {
            home,
            remotes: HashMap::new(),
        }
    }
    /// `false` si l'origine est invalide ou vide.
    pub fn insert(&mut self, origin: &str, client: C) -> bool {
        match key(origin) {
            Some(k) => {
                self.remotes.insert(k, client);
                true
            }
            None => false,
        }
    }
    pub fn remove(&mut self, origin: &str) -> Option<C> {
        self.remotes.remove(&key(origin)?)
    }
    /// Résolution **stricte** (`apiAt`) : `""` → home, origine inconnue → `None`, jamais de
    /// repli sur home (une requête ne doit pas partir vers la mauvaise instance).
    pub fn api_for_origin(&self, origin: &str) -> Option<&C> {
        if origin.is_empty() {
            return Some(&self.home);
        }
        self.remotes.get(&key(origin)?)
    }
    /// Résolution tolérante (`getApiForOrigin`) : inconnu → home.
    pub fn api_or_home(&self, origin: &str) -> &C {
        self.api_for_origin(origin).unwrap_or(&self.home)
    }
}

/// Origine de chaque canal (`channelOriginMap`) ; absent = instance d'accueil (`""`).
#[derive(Clone, Default)]
pub struct ChannelOrigins(Arc<RwLock<HashMap<Snowflake, String>>>);

impl ChannelOrigins {
    pub fn new() -> Self {
        Self::default()
    }
    /// Remplace les canaux de `origin` (les autres origines sont conservées).
    pub fn replace_origin(&self, origin: &str, channels: &[Snowflake]) {
        let Some(k) = key(origin) else { return };
        let mut g = self.0.write().unwrap();
        g.retain(|_, o| *o != k);
        g.extend(channels.iter().map(|c| (*c, k.clone())));
    }
    pub fn remove_origin(&self, origin: &str) {
        if let Some(k) = key(origin) {
            self.0.write().unwrap().retain(|_, o| *o != k);
        }
    }
    pub fn origin_of(&self, channel: Snowflake) -> String {
        self.0
            .read()
            .unwrap()
            .get(&channel)
            .cloned()
            .unwrap_or_default()
    }
}

/// État d'un pair annoncé par le serveur (`federation_peer_*`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum PeerNotice {
    Active,
    Rejected {
        reason: String,
        code: Option<String>,
    },
    ResetDetected,
}

#[derive(Default)]
struct FedInner {
    peers: HashMap<String, PeerNotice>,
    approvals: Vec<ApprovalRequest>,
    approvals_stale: bool,
    subscriptions: Vec<PeeringSubscription>,
    notifications: Vec<PeeringNotification>,
    subscriptions_stale: bool,
    notifications_stale: bool,
}

/// Peering gate de l'utilisateur (home). Les événements WS `peering_*` n'ont pas de charge
/// utile : ils marquent la liste « périmée » et l'application relit via HTTP.
#[derive(Clone, Default)]
pub struct FederationStore(Arc<RwLock<FedInner>>);

impl FederationStore {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn replace_subscriptions(&self, v: Vec<PeeringSubscription>) {
        let mut g = self.0.write().unwrap();
        g.subscriptions = v;
        g.subscriptions_stale = false;
    }
    pub fn replace_notifications(&self, v: Vec<PeeringNotification>) {
        let mut g = self.0.write().unwrap();
        g.notifications = v;
        g.notifications_stale = false;
    }
    pub fn subscriptions(&self) -> Vec<PeeringSubscription> {
        self.0.read().unwrap().subscriptions.clone()
    }
    pub fn notifications(&self) -> Vec<PeeringNotification> {
        self.0.read().unwrap().notifications.clone()
    }
    pub fn remove_subscription(&self, id: &str) -> bool {
        let mut g = self.0.write().unwrap();
        let n = g.subscriptions.len();
        g.subscriptions.retain(|s| s.id != id);
        g.subscriptions.len() != n
    }
    pub fn mark_read(&self, id: &str, at: i64) -> bool {
        let mut g = self.0.write().unwrap();
        g.notifications
            .iter_mut()
            .find(|n| n.id == id && n.read_at.is_none())
            .map(|n| n.read_at = Some(at))
            .is_some()
    }
    pub fn mark_all_read(&self, at: i64) -> usize {
        let mut g = self.0.write().unwrap();
        g.notifications
            .iter_mut()
            .filter(|n| n.read_at.is_none())
            .map(|n| n.read_at = Some(at))
            .count()
    }
    pub fn unread_count(&self) -> usize {
        self.0
            .read()
            .unwrap()
            .notifications
            .iter()
            .filter(|n| n.read_at.is_none())
            .count()
    }
    /// `true` si l'état du pair a changé. Origine invalide → ignoré.
    pub fn set_peer(&self, origin: &str, notice: PeerNotice) -> bool {
        let Some(k) = key(origin) else { return false };
        self.0.write().unwrap().peers.insert(k, notice.clone()) != Some(notice)
    }
    pub fn peer(&self, origin: &str) -> Option<PeerNotice> {
        self.0.read().unwrap().peers.get(&key(origin)?).cloned()
    }
    /// File d'approbation de pairage (admin). Remplacer efface le drapeau « périmé ».
    pub fn replace_approvals(&self, v: Vec<ApprovalRequest>) {
        let mut g = self.0.write().unwrap();
        g.approvals = v;
        g.approvals_stale = false;
    }
    pub fn approvals(&self) -> Vec<ApprovalRequest> {
        self.0.read().unwrap().approvals.clone()
    }
    /// Après approbation ou refus réussi.
    pub fn remove_approval(&self, id: &str) -> bool {
        let mut g = self.0.write().unwrap();
        let n = g.approvals.len();
        g.approvals.retain(|a| a.id != id);
        g.approvals.len() != n
    }
    pub fn mark_approvals_stale(&self) {
        self.0.write().unwrap().approvals_stale = true;
    }
    pub fn approvals_stale(&self) -> bool {
        self.0.read().unwrap().approvals_stale
    }
    pub fn mark_subscriptions_stale(&self) {
        self.0.write().unwrap().subscriptions_stale = true;
    }
    pub fn mark_notifications_stale(&self) {
        self.0.write().unwrap().notifications_stale = true;
    }
    /// `(abonnements, notifications)` à relire.
    pub fn stale(&self) -> (bool, bool) {
        let g = self.0.read().unwrap();
        (g.subscriptions_stale, g.notifications_stale)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(origin: &str, status: InstanceStatus) -> InstanceInfo {
        InstanceInfo {
            origin: origin.into(),
            label: "L".into(),
            username: "u@n".into(),
            remote_user_id: "9".into(),
            status,
            added_at: 1,
            last_connected_at: None,
            disconnected_at: None,
            error: None,
        }
    }

    #[test]
    fn host_identity() {
        assert_eq!(
            host_of("HTTPS://Orbit.Example:8443/path?x"),
            "orbit.example"
        );
        assert_eq!(host_of("orbit.example"), "orbit.example");
        assert_eq!(host_of("https://u@h.example/"), "h.example");
        assert_eq!(host_of(""), "");
    }

    #[test]
    fn routing_urls() {
        let r = OriginAwareRouting::new("https://Orbit.example/").unwrap();
        assert_eq!(
            (r.api_url.as_str(), r.ws_url.as_str()),
            ("https://orbit.example", "wss://orbit.example/ws")
        );
        let l = OriginAwareRouting::new("http://localhost:3000").unwrap();
        assert_eq!(l.ws_url, "ws://localhost:3000/ws");
        assert!(OriginAwareRouting::new("").is_none());
        assert!(OriginAwareRouting::new("http://evil.example").is_none());
    }

    #[test]
    fn store_is_strict_and_connected_only() {
        let s = InstanceStore::new();
        assert!(!s.upsert(info("", InstanceStatus::Connected)));
        assert!(s.upsert(info("https://Orbit.example/", InstanceStatus::Connected)));
        assert!(s.upsert(info("https://down.example", InstanceStatus::Unreachable)));
        assert!(s.get_api_for_origin("https://orbit.example").is_some());
        assert!(s.get_api_for_origin("https://down.example").is_none());
        assert!(s.get_api_for_origin("https://unknown.example").is_none());
        assert!(s.get_api_for_origin("").is_none());
        assert_eq!(
            s.origin_for_host("ORBIT.example:443").as_deref(),
            Some("https://orbit.example")
        );
        assert_eq!(s.origin_for_host("down.example"), None);
        assert!(s.set_status("https://down.example", InstanceStatus::Connected, None));
        assert!(!s.set_status("https://down.example", InstanceStatus::Connected, None));
        assert!(s.get_api_for_origin("https://down.example").is_some());
        assert!(s.remove("https://orbit.example"));
        assert!(!s.remove("https://orbit.example"));
        assert_eq!(s.list().len(), 1);
    }

    #[test]
    fn registry_roundtrip() {
        let s = InstanceStore::new();
        let mk = |o: &str, st: &str| RegistryEntry {
            origin: o.into(),
            label: "x".into(),
            username: "u".into(),
            remote_user_id: "1".into(),
            status: st.into(),
            added_at: 2,
            last_connected_at: Some(3),
            disconnected_at: None,
            error_message: Some("e".into()),
        };
        let skipped = s.load_registry(&[
            mk("https://a.example", "auth_expired"),
            mk("https://b.example", "weird"),
            mk("http://plain.example", "connected"),
        ]);
        assert_eq!(skipped, 1);
        assert_eq!(
            s.get("https://a.example").unwrap().status,
            InstanceStatus::AuthExpired
        );
        assert_eq!(
            s.get("https://b.example").unwrap().status,
            InstanceStatus::Disconnected
        );
        let out = s.registry_entries();
        assert_eq!(out[0].status, "auth_expired");
        assert_eq!(out[1].status, "disconnected");
        assert_eq!(out[0].error_message.as_deref(), Some("e"));
        // Connecting n'est pas persistant.
        s.set_status("https://a.example", InstanceStatus::Connecting, None);
        assert_eq!(s.registry_entries()[0].status, "disconnected");
    }

    #[test]
    fn router_strict_vs_fallback() {
        let mut r = OriginRouter::new("home");
        assert!(r.insert("https://o.example/", "orbit"));
        assert!(!r.insert("", "bad"));
        assert_eq!(r.api_for_origin(""), Some(&"home"));
        assert_eq!(r.api_for_origin("https://O.example"), Some(&"orbit"));
        assert_eq!(r.api_for_origin("https://x.example"), None);
        assert_eq!(r.api_for_origin("not a url"), None);
        assert_eq!(*r.api_or_home("https://x.example"), "home");
        assert_eq!(*r.api_or_home("https://o.example"), "orbit");
        assert_eq!(r.remove("https://o.example"), Some("orbit"));
        assert_eq!(r.api_for_origin("https://o.example"), None);
    }

    #[test]
    fn channel_origins() {
        let c = ChannelOrigins::new();
        let sf = |n: u64| Snowflake::parse(&n.to_string()).unwrap();
        let (a, b, h) = (sf(1), sf(2), sf(3));
        c.replace_origin("https://o.example", &[a, b]);
        assert_eq!(c.origin_of(a), "https://o.example");
        assert_eq!(c.origin_of(h), "");
        c.replace_origin("https://o.example", &[b]);
        assert_eq!(c.origin_of(a), "");
        c.replace_origin("https://p.example", &[a]);
        c.remove_origin("https://o.example");
        assert_eq!(
            (c.origin_of(b), c.origin_of(a)),
            ("".into(), "https://p.example".to_owned())
        );
    }

    #[test]
    fn epoch_guard_detects_without_retrusting() {
        let g = EpochGuard::new();
        let o = "https://p.example";
        assert_eq!(g.observe(o, None), Some(EpochVerdict::Unknown));
        assert_eq!(g.observe(o, Some("")), Some(EpochVerdict::Unknown));
        assert_eq!(g.baseline(o), None);
        assert_eq!(g.observe(o, Some("a")), Some(EpochVerdict::Learned));
        assert_eq!(
            g.observe("https://P.example/", Some("a")),
            Some(EpochVerdict::Same)
        );
        assert_eq!(
            g.observe(o, Some("b")),
            Some(EpochVerdict::Reset {
                dead: "a".into(),
                observed: "b".into()
            })
        );
        assert_eq!(g.observe(o, Some("b")), Some(EpochVerdict::AlreadyFlagged));
        assert_eq!(g.baseline(o).as_deref(), Some("a"));
        // Une troisième incarnation redéclenche, la base d'origine reste le mort.
        assert!(
            matches!(g.observe(o, Some("c")), Some(EpochVerdict::Reset { dead, .. }) if dead == "a")
        );
        // Epoch absent après reset : pas de détection.
        assert_eq!(g.observe(o, None), Some(EpochVerdict::Unknown));
        g.forget(o);
        assert_eq!(g.observe(o, Some("b")), Some(EpochVerdict::Learned));
        assert_eq!(g.observe("", Some("x")), None);
    }

    #[test]
    fn peer_notices() {
        let f = FederationStore::new();
        assert!(f.set_peer("https://p.example", PeerNotice::Active));
        assert!(!f.set_peer("https://p.example/", PeerNotice::Active));
        assert!(f.set_peer("https://p.example", PeerNotice::ResetDetected));
        assert_eq!(f.peer("https://p.example"), Some(PeerNotice::ResetDetected));
        assert!(!f.set_peer("", PeerNotice::Active));
    }

    #[test]
    fn approval_queue() {
        let f = FederationStore::new();
        let a = |id: &str| ApprovalRequest {
            id: id.into(),
            direction: "inbound".into(),
            origin: "https://a.example".into(),
            instance_name: None,
            requested_at: 1,
            expires_at: 2,
            subscribers: None,
        };
        f.mark_approvals_stale();
        assert!(f.approvals_stale());
        f.replace_approvals(vec![a("1"), a("2")]);
        assert!(!f.approvals_stale());
        assert!(f.remove_approval("1"));
        assert!(!f.remove_approval("1"));
        assert_eq!(f.approvals().len(), 1);
    }

    #[test]
    fn peering_store() {
        let f = FederationStore::new();
        let n = |id: &str, read: Option<i64>| PeeringNotification {
            id: id.into(),
            kind: "approved".into(),
            peer_origin: "https://p.example".into(),
            trigger_reason: "friend_add".into(),
            trigger_target: "t".into(),
            created_at: 1,
            read_at: read,
        };
        f.replace_notifications(vec![n("1", None), n("2", None), n("3", Some(9))]);
        assert_eq!(f.unread_count(), 2);
        assert!(f.mark_read("1", 10));
        assert!(!f.mark_read("1", 11));
        assert!(!f.mark_read("3", 11));
        assert_eq!(f.mark_all_read(12), 1);
        assert_eq!(f.unread_count(), 0);
        f.replace_subscriptions(vec![PeeringSubscription {
            id: "s".into(),
            request_id: "r".into(),
            peer_origin: "https://p.example".into(),
            peer_instance_name: None,
            trigger_reason: "space_join".into(),
            trigger_target: "x".into(),
            created_at: 1,
        }]);
        assert!(f.remove_subscription("s"));
        assert!(!f.remove_subscription("s"));
        f.mark_subscriptions_stale();
        assert_eq!(f.stale(), (true, false));
        f.replace_subscriptions(vec![]);
        assert_eq!(f.stale(), (false, false));
    }
}
