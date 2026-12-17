//! État de l'UI (modèle Elm) : pur, sans rendu, testable.
use bs_core::{Auth, ChannelGate, JumpToMessage, Stores, PAGE_SIZE};
use bs_protocol::Snowflake;
use std::collections::HashSet;

/// État de chargement de la zone messages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Load {
    Idle,
    /// Première page d'un canal : la liste est remplacée par « Chargement… ».
    Loading,
    /// Page plus ancienne : la liste reste affichée.
    LoadingOlder,
}

/// Événements de l'UI.
#[derive(Clone, Debug, PartialEq)]
pub enum Msg {
    SelectSpace(Snowflake),
    SelectChannel(Snowflake),
    DraftChanged(String),
    Send,
    /// Défilement de la liste ; `at_top` = haut atteint (pagination arrière).
    Scrolled {
        at_top: bool,
    },
    /// Cadence régulière : rafraîchit la vue (les stores sont alimentés par le WS)
    /// et accuse réception des messages arrivés dans le canal ouvert.
    Tick,
    /// Message envoyé (déjà inséré dans le store).
    Sent,
    SendFailed {
        content: String,
        error: String,
    },
    /// Page d'historique reçue et insérée (`count` messages).
    PageLoaded {
        channel: Snowflake,
        count: usize,
    },
    Failed(String),
    DismissError,
    /// Saut vers un message (ex. depuis un résultat de recherche).
    JumpTo(JumpToMessage),
    /// Fenêtre `around` reçue et insérée dans les stores.
    JumpLoaded {
        channel: Snowflake,
        message: Snowflake,
    },
}

/// Actions réseau demandées par l'UI ; exécutées par `app::update`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// `POST /api/channels/:id/messages`
    SendMessage { channel: Snowflake, content: String },
    /// `channel_ack` jusqu'au dernier message du canal.
    MarkRead(Snowflake),
    /// Messages les plus récents (canal jamais chargé).
    LoadLatest(Snowflake),
    /// Page plus ancienne que le plus vieux message connu.
    LoadOlder(Snowflake),
    /// Fenêtre centrée sur `message` (remplace les messages chargés du canal).
    LoadAround {
        channel: Snowflake,
        message: Snowflake,
    },
}

pub struct State {
    pub stores: Stores,
    pub me: Option<Auth>,
    pub selected_space: Option<Snowflake>,
    pub selected_channel: Option<Snowflake>,
    pub draft: String,
    pub load: Load,
    pub error: Option<String>,
    pub effects: Vec<Effect>,
    /// Canaux dont tout l'historique est chargé (page plus courte que `PAGE_SIZE`).
    pub exhausted: HashSet<Snowflake>,
    /// Message cible d'un saut, à mettre en évidence.
    pub highlight: Option<Snowflake>,
    /// Le prochain rendu doit faire défiler jusqu'à `highlight` (consommé par `app::update`).
    pub scroll_to_highlight: bool,
    /// Canaux dont les messages chargés sont une fenêtre `around` non contiguë avec les plus
    /// récents : pas d'accusé de lecture, et rechargés depuis le début à la prochaine sélection.
    pub detached: HashSet<Snowflake>,
}

impl State {
    pub fn new(stores: Stores, me: Option<Auth>) -> Self {
        Self {
            stores,
            me,
            selected_space: None,
            selected_channel: None,
            draft: String::new(),
            load: Load::Idle,
            error: None,
            effects: Vec::new(),
            exhausted: HashSet::new(),
            highlight: None,
            scroll_to_highlight: false,
            detached: HashSet::new(),
        }
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::SelectSpace(id) => {
                if self.stores.spaces.contains(id) && self.selected_space != Some(id) {
                    self.selected_space = Some(id);
                    self.selected_channel = None;
                    self.highlight = None;
                    self.draft.clear();
                }
            }
            Msg::SelectChannel(id) => {
                // Le canal doit exister et appartenir à l'espace sélectionné.
                let ok = self
                    .stores
                    .channels
                    .get(id)
                    .is_some_and(|c| Some(c.space_id) == self.selected_space);
                if ok && self.selected_channel != Some(id) {
                    self.selected_channel = Some(id);
                    self.highlight = None;
                    if self.detached.remove(&id) {
                        // Fenêtre `around` : repartir des messages les plus récents.
                        self.stores.messages.replace_channel(id, []);
                        self.exhausted.remove(&id);
                    }
                    if self.stores.messages.latest_id(id).is_some() {
                        self.load = Load::Idle;
                        self.mark_read(id);
                    } else if self.exhausted.contains(&id) {
                        self.load = Load::Idle; // canal vide déjà chargé
                    } else {
                        self.load = Load::Loading;
                        self.effects.push(Effect::LoadLatest(id));
                    }
                }
            }
            Msg::DraftChanged(s) => self.draft = s,
            Msg::Send => {
                let content = self.draft.trim();
                if let (Some(channel), false, true) =
                    (self.selected_channel, content.is_empty(), self.can_send())
                {
                    self.effects.push(Effect::SendMessage {
                        channel,
                        content: content.to_owned(),
                    });
                    self.draft.clear();
                }
            }
            Msg::Scrolled { at_top } => {
                if let (true, Some(c), Load::Idle) = (at_top, self.selected_channel, &self.load) {
                    if !self.exhausted.contains(&c) {
                        self.load = Load::LoadingOlder;
                        self.effects.push(Effect::LoadOlder(c));
                    }
                }
            }
            Msg::Tick => {
                if let Some(c) = self.selected_channel {
                    if self.stores.unread.is_unread(c) {
                        self.mark_read(c);
                    }
                }
            }
            Msg::Sent => {}
            Msg::SendFailed { content, error } => {
                // Rend le texte à l'utilisateur pour qu'il puisse renvoyer.
                if self.draft.is_empty() {
                    self.draft = content;
                }
                self.error = Some(error);
            }
            Msg::PageLoaded { channel, count } => {
                if count < PAGE_SIZE as usize {
                    self.exhausted.insert(channel);
                }
                if self.selected_channel == Some(channel) {
                    self.load = Load::Idle;
                    self.error = None;
                    self.mark_read(channel);
                }
            }
            Msg::Failed(e) => {
                self.load = Load::Idle;
                self.error = Some(e);
            }
            Msg::DismissError => self.error = None,
            Msg::JumpTo(j) => self.jump(j),
            Msg::JumpLoaded { channel, message } => {
                self.detached.insert(channel);
                self.exhausted.remove(&channel);
                if self.selected_channel == Some(channel) {
                    self.load = Load::Idle;
                    if self
                        .stores
                        .messages
                        .get(message)
                        .is_some_and(|m| m.channel_id == channel)
                    {
                        self.error = None;
                        self.highlight = Some(message);
                        self.scroll_to_highlight = true;
                    } else {
                        self.error = Some("message introuvable".into());
                    }
                }
            }
        }
    }

    /// Ouvre le canal de `j` (en changeant d'espace si besoin) puis met le message en évidence,
    /// en chargeant la fenêtre autour de lui s'il n'est pas déjà en mémoire.
    fn jump(&mut self, j: JumpToMessage) {
        let Some(ch) = self.stores.channels.get(j.channel_id) else {
            self.error = Some("canal inconnu".into());
            return;
        };
        if !ChannelGate::for_channel(&ch).can_read_history() {
            self.error = Some("historique de ce canal inaccessible".into());
            return;
        }
        if self.selected_space != Some(ch.space_id) {
            self.selected_space = Some(ch.space_id);
            self.draft.clear();
        }
        if self.selected_channel != Some(ch.id) {
            self.selected_channel = Some(ch.id);
            self.draft.clear();
        }
        self.error = None;
        if self
            .stores
            .messages
            .get(j.message_id)
            .is_some_and(|m| m.channel_id == ch.id)
        {
            self.load = Load::Idle;
            self.highlight = Some(j.message_id);
            self.scroll_to_highlight = true;
        } else {
            self.highlight = None;
            self.load = Load::Loading;
            self.effects.push(Effect::LoadAround {
                channel: ch.id,
                message: j.message_id,
            });
        }
    }

    /// Permissions du canal ouvert (`None` : aucun canal ouvert).
    pub fn gate(&self) -> Option<ChannelGate> {
        let ch = self.stores.channels.get(self.selected_channel?)?;
        Some(ChannelGate::for_channel(&ch))
    }

    /// Le composer est utilisable : canal ouvert et `SEND_MESSAGES` (ou permissions inconnues).
    pub fn can_send(&self) -> bool {
        self.gate().is_some_and(|g| g.can_send())
    }

    /// Identifiant de l'utilisateur connecté.
    pub fn my_id(&self) -> Option<Snowflake> {
        self.me.as_ref()?.user.id.parse().ok()
    }

    /// Suppression proposée (auteur ou `MANAGE_MESSAGES`). Aucun bouton ne l'utilise
    /// encore : l'édition/suppression n'est pas implémentée en M1.
    pub fn can_delete(&self, m: &bs_core::Message) -> bool {
        matches!((self.gate(), self.my_id()), (Some(g), Some(me)) if g.can_delete(m, me))
    }

    /// Édition proposée (auteur, message non système).
    pub fn can_edit(&self, m: &bs_core::Message) -> bool {
        matches!((self.gate(), self.my_id()), (Some(g), Some(me)) if g.can_edit(m, me))
    }

    /// File un accusé de lecture et efface le compteur localement (optimiste ;
    /// le serveur confirme par `channel_ack`/`channel_unread_count`).
    fn mark_read(&mut self, channel: Snowflake) {
        // Une fenêtre `around` n'inclut pas forcément les derniers messages : ne rien accuser.
        if self.detached.contains(&channel) {
            return;
        }
        if self.stores.messages.latest_id(channel).is_some() {
            self.stores.unread.clear_channel(channel);
            self.effects.push(Effect::MarkRead(channel));
        }
    }

    /// Nom affiché pour l'auteur : le serveur n'envoie que `userId` dans
    /// `Message` ; seul l'utilisateur connecté est résolu pour l'instant.
    pub fn author_label(&self, user_id: Snowflake) -> String {
        match &self.me {
            Some(a) if a.user.id.parse::<Snowflake>().ok() == Some(user_id) => {
                a.user.username.clone()
            }
            _ => format!("#{user_id}"),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bs_core::{Channel, ChannelKind, Message, Origin, Space};
    use bs_protocol::{Secret, User};

    fn sf(n: u64) -> Snowflake {
        Snowflake::parse(&n.to_string()).unwrap()
    }
    fn msg(id: u64, ch: u64) -> Message {
        Message {
            id: sf(id),
            channel_id: sf(ch),
            user_id: sf(7),
            content: Some("hi".into()),
            created_at: 0,
            edited_at: None,
            is_system: false,
            embeds: vec![],
        }
    }
    fn chan(id: u64, space: u64) -> Channel {
        Channel {
            id: sf(id),
            space_id: sf(space),
            name: "c".into(),
            kind: ChannelKind::Text,
            position: 0,
            permissions: None,
        }
    }

    /// Espaces 1 et 2 ; canal 10 (espace 1, un message), 20 (espace 2), 11 (espace 1, jamais chargé).
    fn state() -> State {
        let st = Stores::new();
        for id in [1, 2] {
            st.spaces.upsert(Space {
                id: sf(id),
                name: format!("s{id}"),
                owner_id: sf(9),
                created_at: 0,
            });
        }
        st.channels.upsert(chan(10, 1));
        st.channels.upsert(chan(11, 1));
        st.channels.upsert(chan(20, 2));
        st.messages.upsert(msg(100, 10));
        let user: User =
            serde_json::from_str(r#"{"id":"7","username":"moi","status":"online"}"#).unwrap();
        let me = Auth {
            token: Secret::new("t".into()),
            user,
            instance: Origin::new("https://x.org").unwrap(),
        };
        State::new(st, Some(me))
    }
    fn open(s: &mut State, space: u64, ch: u64) {
        s.update(Msg::SelectSpace(sf(space)));
        s.update(Msg::SelectChannel(sf(ch)));
    }

    #[test]
    fn select_loaded_channel_marks_read_without_loading() {
        let mut s = state();
        s.update(Msg::SelectChannel(sf(10))); // espace non choisi : ignoré
        assert_eq!(s.selected_channel, None);
        s.stores.unread.merge([(sf(10), 3)]);
        open(&mut s, 1, 10);
        assert_eq!((s.selected_channel, &s.load), (Some(sf(10)), &Load::Idle));
        assert_eq!(s.effects, [Effect::MarkRead(sf(10))]);
        assert!(!s.stores.unread.is_unread(sf(10))); // optimiste
    }

    #[test]
    fn select_unloaded_channel_loads_latest_then_marks_read() {
        let mut s = state();
        open(&mut s, 1, 11);
        assert_eq!(s.load, Load::Loading);
        assert_eq!(s.effects, [Effect::LoadLatest(sf(11))]);
        s.effects.clear();
        s.stores.messages.upsert(msg(300, 11)); // l'exécuteur a inséré la page
        s.update(Msg::PageLoaded {
            channel: sf(11),
            count: 1,
        });
        assert_eq!(s.load, Load::Idle);
        assert_eq!(s.effects, [Effect::MarkRead(sf(11))]);
        assert!(s.exhausted.contains(&sf(11))); // 1 < PAGE_SIZE : historique complet
    }

    #[test]
    fn empty_channel_is_not_reloaded_once_exhausted() {
        let mut s = state();
        open(&mut s, 1, 11);
        s.update(Msg::PageLoaded {
            channel: sf(11),
            count: 0,
        });
        s.update(Msg::SelectChannel(sf(10)));
        s.effects.clear();
        s.update(Msg::SelectChannel(sf(11)));
        assert!(s.effects.is_empty());
        assert_eq!(s.load, Load::Idle);
    }

    #[test]
    fn channel_of_other_space_and_unknown_space_rejected() {
        let mut s = state();
        s.update(Msg::SelectSpace(sf(1)));
        s.update(Msg::SelectChannel(sf(20)));
        assert_eq!(s.selected_channel, None);
        s.update(Msg::SelectSpace(sf(99)));
        assert_eq!(s.selected_space, Some(sf(1)));
    }

    #[test]
    fn changing_space_resets_channel_and_draft() {
        let mut s = state();
        open(&mut s, 1, 10);
        s.update(Msg::DraftChanged("x".into()));
        s.update(Msg::SelectSpace(sf(2)));
        assert_eq!((s.selected_channel, s.draft.as_str()), (None, ""));
    }

    #[test]
    fn send_trims_queues_and_clears() {
        let mut s = state();
        s.update(Msg::DraftChanged("  yo ".into()));
        s.update(Msg::Send); // aucun canal : rien
        assert_eq!(s.draft, "  yo ");
        open(&mut s, 1, 10);
        s.update(Msg::DraftChanged("  yo ".into())); // le changement d'espace a vidé le brouillon
        s.effects.clear();
        s.update(Msg::Send);
        assert_eq!(
            s.effects,
            [Effect::SendMessage {
                channel: sf(10),
                content: "yo".into()
            }]
        );
        assert!(s.draft.is_empty());
        s.update(Msg::DraftChanged("   ".into()));
        s.update(Msg::Send); // vide : rien
        assert_eq!(s.effects.len(), 1);
    }

    #[test]
    fn send_failure_restores_draft_and_shows_error() {
        let mut s = state();
        s.update(Msg::SendFailed {
            content: "yo".into(),
            error: "429".into(),
        });
        assert_eq!((s.draft.as_str(), s.error.as_deref()), ("yo", Some("429")));
        s.update(Msg::DraftChanged("autre".into()));
        s.update(Msg::SendFailed {
            content: "yo2".into(),
            error: "x".into(),
        });
        assert_eq!(s.draft, "autre"); // ne pas écraser une nouvelle saisie
    }

    #[test]
    fn scroll_top_loads_older_once_until_page_arrives() {
        let mut s = state();
        s.update(Msg::Scrolled { at_top: true }); // aucun canal
        assert!(s.effects.is_empty());
        open(&mut s, 1, 10);
        s.effects.clear();
        s.update(Msg::Scrolled { at_top: false });
        assert!(s.effects.is_empty());
        s.update(Msg::Scrolled { at_top: true });
        assert_eq!(
            (s.effects.clone(), &s.load),
            (vec![Effect::LoadOlder(sf(10))], &Load::LoadingOlder)
        );
        s.update(Msg::Scrolled { at_top: true }); // déjà en cours : pas de doublon
        assert_eq!(s.effects.len(), 1);
        s.update(Msg::PageLoaded {
            channel: sf(10),
            count: PAGE_SIZE as usize,
        });
        assert_eq!(s.load, Load::Idle);
        assert!(!s.exhausted.contains(&sf(10)));
        s.effects.clear();
        s.update(Msg::Scrolled { at_top: true });
        assert_eq!(s.effects, [Effect::LoadOlder(sf(10))]);
        s.update(Msg::PageLoaded {
            channel: sf(10),
            count: 3,
        }); // page courte : fin d'historique
        s.effects.clear();
        s.update(Msg::Scrolled { at_top: true });
        assert!(s.effects.is_empty());
    }

    #[test]
    fn tick_acks_new_messages_in_open_channel_only() {
        let mut s = state();
        open(&mut s, 1, 10);
        s.effects.clear();
        s.update(Msg::Tick);
        assert!(s.effects.is_empty());
        s.stores.unread.merge([(sf(10), 1), (sf(11), 4)]);
        s.update(Msg::Tick);
        assert_eq!(s.effects, [Effect::MarkRead(sf(10))]);
        assert!(s.stores.unread.is_unread(sf(11))); // canal non ouvert : reste non lu
        s.update(Msg::Tick); // plus de non-lu : pas de nouvel accusé
        assert_eq!(s.effects.len(), 1);
    }

    #[test]
    fn page_for_other_channel_does_not_touch_load_state() {
        let mut s = state();
        open(&mut s, 1, 10);
        s.update(Msg::Scrolled { at_top: true });
        s.update(Msg::PageLoaded {
            channel: sf(20),
            count: 50,
        });
        assert_eq!(s.load, Load::LoadingOlder);
    }

    #[test]
    fn error_set_and_dismissed() {
        let mut s = state();
        open(&mut s, 1, 11);
        s.update(Msg::Failed("boom".into()));
        assert_eq!((s.error.as_deref(), &s.load), (Some("boom"), &Load::Idle));
        s.update(Msg::DismissError);
        assert!(s.error.is_none());
    }

    #[test]
    fn author_label_resolves_me_only() {
        let s = state();
        assert_eq!(s.author_label(sf(7)), "moi");
        assert_eq!(s.author_label(sf(8)), "#8");
    }

    #[test]
    fn composer_gated_by_send_messages() {
        use bs_protocol::permissions::bit;
        let mut s = state();
        assert!(!s.can_send()); // aucun canal ouvert
        open(&mut s, 1, 10);
        assert!(s.can_send()); // permissions inconnues : le serveur tranche
        let mut c = s.stores.channels.get(sf(10)).unwrap();
        c.permissions = Some(bit::VIEW_CHANNEL | bit::READ_MESSAGE_HISTORY);
        s.stores.channels.upsert(c.clone());
        assert!(!s.can_send());
        s.update(Msg::DraftChanged("yo".into()));
        s.effects.clear();
        s.update(Msg::Send); // refusé côté client, rien n'est mis en file
        assert!(s.effects.is_empty());
        assert_eq!(s.draft, "yo"); // le brouillon est conservé
        c.permissions = Some(bit::VIEW_CHANNEL | bit::SEND_MESSAGES);
        s.stores.channels.upsert(c);
        s.update(Msg::Send);
        assert_eq!(s.effects.len(), 1);
    }

    #[test]
    fn edit_delete_follow_author_and_manage_messages() {
        use bs_protocol::permissions::bit;
        let mut s = state();
        open(&mut s, 1, 10);
        let mut c = s.stores.channels.get(sf(10)).unwrap();
        c.permissions = Some(bit::VIEW_CHANNEL | bit::SEND_MESSAGES);
        s.stores.channels.upsert(c.clone());
        let mine = msg(1, 10); // auteur 7 = moi
        let mut theirs = msg(2, 10);
        theirs.user_id = sf(8);
        assert!(s.can_edit(&mine) && s.can_delete(&mine));
        assert!(!s.can_edit(&theirs) && !s.can_delete(&theirs));
        c.permissions = Some(bit::MANAGE_MESSAGES);
        s.stores.channels.upsert(c);
        assert!(s.can_delete(&theirs) && !s.can_edit(&theirs));
    }

    fn jump(m: u64, c: u64) -> Msg {
        Msg::JumpTo(bs_core::jump_to_message(sf(m), sf(c)))
    }

    #[test]
    fn jump_to_loaded_message_highlights_and_scrolls_without_network() {
        let mut s = state();
        s.update(jump(100, 10)); // espace/canal non sélectionnés : le saut les ouvre
        assert_eq!(
            (s.selected_space, s.selected_channel),
            (Some(sf(1)), Some(sf(10)))
        );
        assert_eq!((s.highlight, s.scroll_to_highlight), (Some(sf(100)), true));
        assert!(s.effects.is_empty());
        assert_eq!(s.load, Load::Idle);
    }
    #[test]
    fn jump_to_unloaded_message_requests_window_then_highlights() {
        let mut s = state();
        s.update(jump(55, 11));
        assert_eq!(s.load, Load::Loading);
        assert_eq!(
            s.effects,
            [Effect::LoadAround {
                channel: sf(11),
                message: sf(55)
            }]
        );
        assert_eq!(s.highlight, None);
        s.effects.clear();
        s.stores
            .messages
            .replace_channel(sf(11), [msg(54, 11), msg(55, 11), msg(56, 11)]);
        s.update(Msg::JumpLoaded {
            channel: sf(11),
            message: sf(55),
        });
        assert_eq!(
            (s.load.clone(), s.highlight, s.scroll_to_highlight),
            (Load::Idle, Some(sf(55)), true)
        );
        assert!(s.detached.contains(&sf(11)));
        assert!(
            s.effects.is_empty(),
            "fenêtre non contiguë : aucun accusé de lecture"
        );
    }
    #[test]
    fn jump_target_missing_from_window_reports_error() {
        let mut s = state();
        s.update(jump(55, 11));
        s.effects.clear();
        s.update(Msg::JumpLoaded {
            channel: sf(11),
            message: sf(55),
        });
        assert_eq!(
            (s.highlight, s.error.as_deref()),
            (None, Some("message introuvable"))
        );
    }
    #[test]
    fn jump_to_unknown_channel_is_refused() {
        let mut s = state();
        s.update(jump(1, 999));
        assert_eq!(
            (s.selected_channel, s.error.as_deref()),
            (None, Some("canal inconnu"))
        );
    }
    #[test]
    fn jump_requires_read_history() {
        let mut s = state();
        let mut c = chan(12, 1);
        c.permissions = Some(bs_protocol::permissions::bit::VIEW_CHANNEL);
        s.stores.channels.upsert(c);
        s.update(jump(5, 12));
        assert!(s.selected_channel.is_none() && s.effects.is_empty() && s.error.is_some());
    }
    #[test]
    fn detached_channel_reloads_latest_when_reselected() {
        let mut s = state();
        s.update(jump(55, 11));
        s.effects.clear();
        s.stores.messages.replace_channel(sf(11), [msg(55, 11)]);
        s.update(Msg::JumpLoaded {
            channel: sf(11),
            message: sf(55),
        });
        s.update(Msg::SelectChannel(sf(10)));
        assert_eq!(s.highlight, None);
        s.effects.clear();
        s.update(Msg::SelectChannel(sf(11)));
        assert_eq!(s.effects, [Effect::LoadLatest(sf(11))]);
        assert!(s.stores.messages.list_by_channel(sf(11)).is_empty());
        assert!(!s.detached.contains(&sf(11)));
    }
}
