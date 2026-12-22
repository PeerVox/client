//! État de l'UI (modèle Elm) : pur, sans rendu, testable.
use bs_core::{
    Auth, ChannelGate, DmChannel, ExploreEntry, JumpToMessage, Session, Stores, PAGE_SIZE,
};
use bs_protocol::{ChosenStatus, Snowflake, UserStatus, VoiceFlags};
use std::{
    collections::HashSet,
    sync::{Arc, Mutex},
};

/// Texte secret saisi (mot de passe) : jamais affiché par `Debug`, donc absent des journaux.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Masked(pub String);

impl std::fmt::Debug for Masked {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Masked(***)")
    }
}

/// Session fraîchement ouverte, transportée par un message (`Msg` doit être `Clone`) :
/// consommée une seule fois par `app::update`. `Debug` n'expose rien (jeton).
#[derive(Clone)]
pub struct SessionSlot(Arc<Mutex<Option<Session>>>);

impl SessionSlot {
    pub fn new(s: Session) -> Self {
        Self(Arc::new(Mutex::new(Some(s))))
    }
    pub fn take(&self) -> Option<Session> {
        self.0.lock().unwrap().take()
    }
}

impl PartialEq for SessionSlot {
    fn eq(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.0, &other.0)
    }
}

impl std::fmt::Debug for SessionSlot {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("SessionSlot(..)")
    }
}

/// Alerte affichée dans l'application (bandeau), faute de notification système.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Toast {
    pub conversation: Snowflake,
    pub is_dm: bool,
    pub message: Snowflake,
    pub text: String,
}

/// Panneau de découverte des espaces publics.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Explore {
    pub query: String,
    pub results: Vec<ExploreEntry>,
    pub loading: bool,
}

/// Plafond de bandeaux affichés ensemble.
pub const MAX_TOASTS: usize = 3;
/// Un groupe compte 2 à 9 amis (+ soi, 10 membres au plus).
pub const GROUP_MIN: usize = 2;
pub const GROUP_MAX: usize = 9;

/// Écran affiché.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Screen {
    /// Connexion / inscription : aucune session.
    SignedOut,
    Chat,
}

/// Champ du formulaire de connexion.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AuthField {
    Instance,
    Username,
    Password,
    Confirm,
    Invite,
}

#[derive(Clone, Debug, Default)]
pub struct AuthForm {
    pub instance: String,
    pub username: String,
    pub password: Masked,
    /// Confirmation du mot de passe (inscription seulement).
    pub confirm: Masked,
    pub invite: String,
    /// `true` : inscription ; `false` : connexion.
    pub register: bool,
    /// Requête en cours : le formulaire est verrouillé.
    pub busy: bool,
}

/// Demande d'authentification poussée vers `app::update`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AuthRequest {
    pub instance: String,
    pub username: String,
    pub password: Masked,
    pub invite: Option<String>,
    pub register: bool,
}

/// Conversation ouverte : canal d'espace ou message privé.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Conversation {
    Channel(Snowflake),
    Dm(Snowflake),
}

impl Conversation {
    /// Identifiant sous lequel `MessageStore` range ses messages.
    pub fn id(self) -> Snowflake {
        match self {
            Self::Channel(i) | Self::Dm(i) => i,
        }
    }
}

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
    /// Saisie dans le formulaire de connexion.
    AuthInput(AuthField, String),
    /// Bascule connexion ↔ inscription.
    AuthToggleMode,
    AuthSubmit,
    AuthFailed(String),
    /// Session ouverte (consommée par `app::update`, qui installe stores et port réseau).
    LoggedIn(SessionSlot),
    Logout,
    SelectSpace(Snowflake),
    SelectChannel(Snowflake),
    /// Affiche la liste des messages privés.
    ShowDms,
    SelectDm(Snowflake),
    /// Ouvre (ou crée) le DM 1-to-1 avec un utilisateur.
    OpenDmWith(Snowflake),
    /// DM ouvert par le serveur et inséré dans le store : le sélectionne.
    DmOpened(DmChannel),
    /// Bouton « messages plus anciens » (même effet que d'atteindre le haut de la liste).
    LoadMore,
    /// Saisie du champ « code ou lien d'invitation ».
    JoinInput(String),
    JoinSubmit,
    /// Espace rejoint (déjà inséré dans les stores) : l'ouvre.
    SpaceJoined(Snowflake),
    /// Demande un code d'invitation pour l'espace ouvert.
    CreateInvite,
    InviteCreated(String),
    DismissNotice,
    ShowExplore,
    ExploreQuery(String),
    ExploreSearch,
    ExploreLoaded(Vec<ExploreEntry>),
    JoinPublic(Snowflake),
    /// Démarre la sélection d'amis pour un groupe.
    GroupStart,
    GroupToggle(Snowflake),
    GroupCreate,
    GroupCancel,
    OpenToast(usize),
    DismissToasts,
    /// Choisit son statut (en ligne, absent, ne pas déranger).
    SetStatus(ChosenStatus),
    /// Action réseau réussie sans suite côté état (statut, signalisation vocale).
    Done,
    /// Rejoint le salon vocal (signalisation `voice_join`).
    JoinVoice(Snowflake),
    LeaveVoice,
    ToggleMute,
    ToggleDeafen,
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
    CreateInvite(Snowflake),
    JoinByCode(String),
    JoinPublic(Snowflake),
    Explore(String),
    CreateGroup(Vec<Snowflake>),
    /// `me` : identifiant à qui reporter le statut dans le store de présence.
    SetStatus {
        me: Snowflake,
        status: ChosenStatus,
    },
    JoinVoice(Snowflake),
    LeaveVoice,
    /// `voice_status` avec les indicateurs souhaités.
    VoiceStatus(VoiceFlags),
    /// Connexion ou inscription (`Connector`).
    Authenticate(AuthRequest),
    /// `POST /api/dm/:id/messages`
    SendDm {
        dm: Snowflake,
        content: String,
    },
    LoadDmLatest(Snowflake),
    LoadDmOlder(Snowflake),
    /// `POST /api/dm {userId}`
    OpenDm(Snowflake),
    /// `POST /api/channels/:id/messages`
    SendMessage {
        channel: Snowflake,
        content: String,
    },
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
    pub screen: Screen,
    pub auth: AuthForm,
    /// La barre latérale montre les messages privés plutôt que les canaux d'un espace.
    pub dm_mode: bool,
    pub selected_dm: Option<Snowflake>,
    /// Le prochain rendu fait défiler la liste jusqu'au dernier message.
    pub scroll_to_end: bool,
    pub join_input: String,
    /// Information non bloquante (code d'invitation créé, espace rejoint).
    pub notice: Option<String>,
    pub toasts: Vec<Toast>,
    pub explore: Option<Explore>,
    /// Sélection d'amis d'un groupe en cours de création.
    pub group_pick: Option<Vec<Snowflake>>,
    /// Le port réseau sait faire de l'audio (`Backend::media_available`) : posé à l'installation
    /// de la session.
    pub media_available: bool,
    /// Muet / sourd souhaités ; le serveur peut imposer plus (restrictions d'espace).
    pub voice_wanted: VoiceFlags,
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
            screen: Screen::Chat,
            auth: AuthForm::default(),
            dm_mode: false,
            selected_dm: None,
            scroll_to_end: false,
            join_input: String::new(),
            notice: None,
            toasts: Vec::new(),
            explore: None,
            group_pick: None,
            media_available: false,
            voice_wanted: VoiceFlags::default(),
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

    /// État sans session : écran de connexion, instance préremplie.
    pub fn signed_out(instance: &str) -> Self {
        let mut s = Self::new(Stores::new(), None);
        s.screen = Screen::SignedOut;
        s.auth.instance = instance.to_owned();
        s
    }

    /// Conversation ouverte (un DM prime quand la barre latérale est en mode DM).
    pub fn conversation(&self) -> Option<Conversation> {
        if self.dm_mode {
            self.selected_dm.map(Conversation::Dm)
        } else {
            self.selected_channel.map(Conversation::Channel)
        }
    }

    /// Première ouverture après connexion : premier espace et son premier canal.
    pub fn open_first(&mut self) {
        let Some(space) = self.stores.spaces.list().first().map(|s| s.id) else {
            return;
        };
        self.update(Msg::SelectSpace(space));
        if let Some(ch) = self.stores.channels.list_by_space(space).first() {
            self.update(Msg::SelectChannel(ch.id));
        }
    }

    fn submit_auth(&mut self) {
        let f = &mut self.auth;
        if f.busy {
            return;
        }
        if f.instance.trim().is_empty() || f.username.trim().is_empty() || f.password.0.is_empty() {
            self.error =
                Some("Renseignez l'instance, le nom d'utilisateur et le mot de passe".into());
            return;
        }
        if f.register && f.password != f.confirm {
            self.error = Some("Les mots de passe ne correspondent pas".into());
            return;
        }
        let invite = f.invite.trim();
        let req = AuthRequest {
            instance: f.instance.trim().to_owned(),
            username: f.username.trim().to_owned(),
            password: f.password.clone(),
            invite: (f.register && !invite.is_empty()).then(|| invite.to_owned()),
            register: f.register,
        };
        f.busy = true;
        self.error = None;
        self.effects.push(Effect::Authenticate(req));
    }

    fn select_dm(&mut self, id: Snowflake) {
        if !self.stores.dms.contains(id) {
            return;
        }
        self.dm_mode = true;
        if self.selected_dm == Some(id) {
            return;
        }
        self.selected_dm = Some(id);
        self.draft.clear();
        self.enter_conversation(id, Effect::LoadDmLatest(id));
    }

    /// Affiche les messages déjà connus ou demande la première page (`load`).
    fn enter_conversation(&mut self, id: Snowflake, load: Effect) {
        if self.stores.messages.latest_id(id).is_some() {
            self.load = Load::Idle;
            self.scroll_to_end = true;
            self.mark_read(id);
        } else if self.exhausted.contains(&id) {
            self.load = Load::Idle; // conversation vide déjà chargée
        } else {
            self.load = Load::Loading;
            self.effects.push(load);
        }
    }

    /// Statut effectif de l'utilisateur connecté (`offline` sans session).
    pub fn my_status(&self) -> UserStatus {
        self.my_id()
            .map_or(UserStatus::Offline, |me| self.stores.presence.status(me))
    }

    /// Salon vocal où l'utilisateur est connecté selon le serveur.
    pub fn my_voice_channel(&self) -> Option<Snowflake> {
        Some(self.stores.voice.get(self.my_id()?)?.channel_id)
    }

    fn join_voice(&mut self, channel: Snowflake) {
        if !self.media_available {
            self.error = Some(
                "Audio indisponible dans cette version : impossible de rejoindre un salon vocal"
                    .into(),
            );
            return;
        }
        // Refus local (salon non vocal, CONNECT refusé) avant tout aller-retour réseau.
        if let Err(e) = bs_core::join_event(&self.stores.channels, channel) {
            self.error = Some(voice_error_text(e));
            return;
        }
        self.error = None;
        self.effects.push(Effect::JoinVoice(channel));
    }

    fn push_voice_flags(&mut self) {
        if self.my_voice_channel().is_some() {
            self.effects.push(Effect::VoiceStatus(self.voice_wanted));
        }
    }

    /// Les alertes levées par les événements WS deviennent des bandeaux, sauf pour la
    /// conversation déjà ouverte (le message est sous les yeux).
    fn collect_alerts(&mut self) {
        let open = self.conversation().map(Conversation::id);
        for a in self.stores.alerts.drain() {
            if open == Some(a.conversation) {
                continue;
            }
            if self.toasts.len() == MAX_TOASTS {
                self.toasts.remove(0);
            }
            self.toasts.push(Toast {
                conversation: a.conversation,
                is_dm: a.is_dm,
                message: a.message,
                text: format!("{} : {}", self.author_label(a.author), a.preview),
            });
        }
    }

    /// Ouvre un espace et son premier canal texte, en quittant découverte et mode DM.
    fn open_space(&mut self, id: Snowflake) {
        self.explore = None;
        self.update(Msg::SelectSpace(id));
        if let Some(ch) = self
            .stores
            .channels
            .list_by_space(id)
            .iter()
            .find(|c| c.kind == bs_core::ChannelKind::Text)
        {
            self.update(Msg::SelectChannel(ch.id));
        }
    }

    fn submit_join(&mut self) {
        let own = self.me.as_ref().map(|a| a.instance.clone());
        match bs_core::parse_invite(&self.join_input, own.as_ref()) {
            Err(e) => self.error = Some(e.to_string()),
            Ok(inv) if inv.origin.is_some() => {
                self.error = Some(
                    "Invitation d'une autre instance : non prise en charge (client mono-instance)"
                        .into(),
                )
            }
            Ok(inv) => {
                self.error = None;
                self.effects.push(Effect::JoinByCode(inv.code));
            }
        }
    }

    fn create_group(&mut self) {
        let Some(pick) = self.group_pick.clone() else {
            return;
        };
        if !(GROUP_MIN..=GROUP_MAX).contains(&pick.len()) {
            self.error = Some(format!(
                "Un groupe compte {GROUP_MIN} à {GROUP_MAX} amis (sélection : {})",
                pick.len()
            ));
            return;
        }
        self.error = None;
        self.effects.push(Effect::CreateGroup(pick));
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::JoinInput(v) => self.join_input = v,
            Msg::JoinSubmit => self.submit_join(),
            Msg::SpaceJoined(id) => {
                self.join_input.clear();
                self.notice = Some("Espace rejoint".into());
                self.open_space(id);
            }
            Msg::CreateInvite => {
                if let (false, Some(space)) = (self.dm_mode, self.selected_space) {
                    self.effects.push(Effect::CreateInvite(space));
                }
            }
            Msg::InviteCreated(code) => {
                self.notice = Some(format!("Code d'invitation : {code}"));
            }
            Msg::DismissNotice => self.notice = None,
            Msg::ShowExplore => {
                self.explore = Some(Explore {
                    loading: true,
                    ..Default::default()
                });
                self.effects.push(Effect::Explore(String::new()));
            }
            Msg::ExploreQuery(q) => {
                if let Some(e) = &mut self.explore {
                    e.query = q;
                }
            }
            Msg::ExploreSearch => {
                if let Some(e) = &mut self.explore {
                    e.loading = true;
                    self.effects
                        .push(Effect::Explore(e.query.trim().to_owned()));
                }
            }
            Msg::ExploreLoaded(list) => {
                if let Some(e) = &mut self.explore {
                    e.loading = false;
                    e.results = list;
                }
            }
            Msg::JoinPublic(id) => {
                if self.stores.spaces.contains(id) {
                    self.open_space(id); // déjà membre : on l'ouvre
                } else {
                    self.effects.push(Effect::JoinPublic(id));
                }
            }
            Msg::GroupStart => {
                self.dm_mode = true;
                self.group_pick = Some(Vec::new());
            }
            Msg::GroupToggle(f) => {
                if let Some(p) = &mut self.group_pick {
                    if let Some(i) = p.iter().position(|x| *x == f) {
                        p.remove(i);
                    } else if self.stores.social.is_friend(f) && p.len() < GROUP_MAX {
                        p.push(f);
                    }
                }
            }
            Msg::GroupCreate => self.create_group(),
            Msg::GroupCancel => self.group_pick = None,
            Msg::OpenToast(i) => {
                if i < self.toasts.len() {
                    let t = self.toasts.remove(i);
                    if t.is_dm {
                        self.explore = None;
                        self.select_dm(t.conversation);
                    } else if let Some(ch) = self.stores.channels.get(t.conversation) {
                        self.explore = None;
                        self.jump(JumpToMessage {
                            channel_id: ch.id,
                            message_id: t.message,
                        });
                    }
                }
            }
            Msg::DismissToasts => self.toasts.clear(),
            Msg::SetStatus(st) => {
                if let (Some(me), true) = (self.my_id(), self.my_status() != UserStatus::from(st)) {
                    self.effects.push(Effect::SetStatus { me, status: st });
                }
            }
            Msg::Done => {}
            Msg::JoinVoice(ch) => self.join_voice(ch),
            Msg::LeaveVoice => {
                if self.my_voice_channel().is_some() {
                    self.effects.push(Effect::LeaveVoice);
                }
            }
            Msg::ToggleMute => {
                self.voice_wanted.is_muted = !self.voice_wanted.is_muted;
                // Sourd implique muet côté client : rendre la parole lève aussi la surdité.
                if !self.voice_wanted.is_muted {
                    self.voice_wanted.is_deafened = false;
                }
                self.push_voice_flags();
            }
            Msg::ToggleDeafen => {
                self.voice_wanted.is_deafened = !self.voice_wanted.is_deafened;
                if self.voice_wanted.is_deafened {
                    self.voice_wanted.is_muted = true;
                }
                self.push_voice_flags();
            }
            Msg::AuthInput(field, v) => {
                if !self.auth.busy {
                    match field {
                        AuthField::Instance => self.auth.instance = v,
                        AuthField::Username => self.auth.username = v,
                        AuthField::Password => self.auth.password = Masked(v),
                        AuthField::Confirm => self.auth.confirm = Masked(v),
                        AuthField::Invite => self.auth.invite = v,
                    }
                }
            }
            Msg::AuthToggleMode => {
                if !self.auth.busy {
                    self.auth.register = !self.auth.register;
                    self.auth.confirm = Masked::default();
                    self.error = None;
                }
            }
            Msg::AuthSubmit => self.submit_auth(),
            Msg::AuthFailed(e) => {
                self.auth.busy = false;
                self.error = Some(e);
            }
            // Installée par `app::update` (qui remplace tout l'état) ; sans effet ici.
            Msg::LoggedIn(_) => {}
            Msg::Logout => {
                let instance = std::mem::take(&mut self.auth.instance);
                let username = std::mem::take(&mut self.auth.username);
                *self = Self::signed_out(&instance);
                self.auth.username = username;
            }
            Msg::ShowDms => {
                self.explore = None;
                self.dm_mode = true;
                self.error = None;
            }
            Msg::SelectDm(id) => self.select_dm(id),
            Msg::OpenDmWith(user) => {
                if Some(user) == self.my_id() {
                    return;
                }
                match self.stores.dms.one_on_one_with(user) {
                    Some(d) => self.select_dm(d.id),
                    None => self.effects.push(Effect::OpenDm(user)),
                }
            }
            Msg::DmOpened(d) => {
                self.error = None;
                self.group_pick = None;
                self.select_dm(d.id);
            }
            Msg::LoadMore => self.update(Msg::Scrolled { at_top: true }),
            Msg::SelectSpace(id) => {
                if self.stores.spaces.contains(id) {
                    self.dm_mode = false;
                    self.explore = None;
                }
                if self.stores.spaces.contains(id) && self.selected_space != Some(id) {
                    self.selected_space = Some(id);
                    self.selected_channel = None;
                    self.highlight = None;
                    self.draft.clear();
                }
            }
            Msg::SelectChannel(id) => {
                // Le canal doit exister et appartenir à l'espace sélectionné.
                let ok = self.stores.channels.get(id).is_some_and(|c| {
                    Some(c.space_id) == self.selected_space && c.kind == bs_core::ChannelKind::Text
                });
                if ok {
                    self.dm_mode = false;
                }
                if ok && self.selected_channel != Some(id) {
                    self.selected_channel = Some(id);
                    self.highlight = None;
                    if self.detached.remove(&id) {
                        // Fenêtre `around` : repartir des messages les plus récents.
                        self.stores.messages.replace_channel(id, []);
                        self.exhausted.remove(&id);
                    }
                    self.enter_conversation(id, Effect::LoadLatest(id));
                }
            }
            Msg::DraftChanged(s) => self.draft = s,
            Msg::Send => {
                let content = self.draft.trim();
                if let (Some(conv), false, true) =
                    (self.conversation(), content.is_empty(), self.can_send())
                {
                    let content = content.to_owned();
                    self.effects.push(match conv {
                        Conversation::Channel(channel) => Effect::SendMessage { channel, content },
                        Conversation::Dm(dm) => Effect::SendDm { dm, content },
                    });
                    self.draft.clear();
                }
            }
            Msg::Scrolled { at_top } => {
                if let (true, Some(conv), Load::Idle) = (at_top, self.conversation(), &self.load) {
                    let c = conv.id();
                    if !self.exhausted.contains(&c) {
                        self.load = Load::LoadingOlder;
                        self.effects.push(match conv {
                            Conversation::Channel(c) => Effect::LoadOlder(c),
                            Conversation::Dm(c) => Effect::LoadDmOlder(c),
                        });
                    }
                }
            }
            Msg::Tick => {
                self.collect_alerts();
                if let Some(c) = self.conversation().map(Conversation::id) {
                    if self.stores.unread.is_unread(c) {
                        self.mark_read(c);
                    }
                }
            }
            Msg::Sent => self.scroll_to_end = true,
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
                if self.conversation().map(Conversation::id) == Some(channel) {
                    // Première page : la liste s'ouvre sur le dernier message.
                    self.scroll_to_end |= self.load == Load::Loading;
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
        // Un saut depuis un bandeau ou une recherche quitte la liste des DM et la découverte.
        self.dm_mode = false;
        self.explore = None;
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
        match self.conversation() {
            // Un DM n'a pas d'override de permissions ; le serveur refuse (ex. destinataire
            // supprimé) et l'erreur est affichée.
            Some(Conversation::Dm(_)) => true,
            Some(Conversation::Channel(_)) => self.gate().is_some_and(|g| g.can_send()),
            None => false,
        }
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
        if let Some(a) = &self.me {
            if a.user.id.parse::<Snowflake>().ok() == Some(user_id) {
                return a.user.username.clone();
            }
        }
        // Les DM et la liste d'amis portent les noms ; un canal d'espace n'en connaît pas d'autre.
        let from_dm = self
            .stores
            .dms
            .list()
            .iter()
            .flat_map(|d| d.members.clone())
            .find(|m| m.id == user_id)
            .map(|m| m.label().to_owned());
        from_dm
            .or_else(|| {
                self.stores
                    .social
                    .friends()
                    .into_iter()
                    .find(|f| f.id == user_id)
                    .map(|f| {
                        f.display_name
                            .filter(|n| !n.is_empty())
                            .unwrap_or(f.username)
                    })
            })
            .unwrap_or_else(|| format!("#{user_id}"))
    }
}

fn voice_error_text(e: bs_core::VoiceError) -> String {
    use bs_core::VoiceError::*;
    match e {
        NotVoiceChannel => "Ce salon n'est pas un salon vocal".into(),
        Missing(p) => format!("Permission manquante : {p}"),
        TargetNotInVoice => "Cet utilisateur n'est pas en vocal".into(),
        SelfTarget => "Action impossible sur soi-même".into(),
        Hierarchy => "Votre rôle ne permet pas cette action".into(),
        InvalidMoveTarget => "Salon de destination invalide".into(),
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
            voice_access_only: false,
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

    // ---- Connexion ----

    fn signed_out() -> State {
        State::signed_out("chat.exemple.fr")
    }
    fn fill(s: &mut State, user: &str, pw: &str) {
        s.update(Msg::AuthInput(AuthField::Username, user.into()));
        s.update(Msg::AuthInput(AuthField::Password, pw.into()));
    }

    #[test]
    fn signed_out_starts_on_the_login_form_with_the_instance() {
        let s = signed_out();
        assert_eq!(s.screen, Screen::SignedOut);
        assert_eq!(s.auth.instance, "chat.exemple.fr");
        assert!(s.me.is_none() && s.conversation().is_none());
    }

    #[test]
    fn submit_requires_all_fields_and_queues_one_authentication() {
        let mut s = signed_out();
        s.update(Msg::AuthSubmit);
        assert!(s.error.is_some() && s.effects.is_empty() && !s.auth.busy);
        fill(&mut s, " alice ", "secret");
        s.update(Msg::AuthSubmit);
        assert!(s.auth.busy && s.error.is_none());
        assert_eq!(
            s.effects,
            [Effect::Authenticate(AuthRequest {
                instance: "chat.exemple.fr".into(),
                username: "alice".into(), // espaces de bord retirés
                password: Masked("secret".into()),
                invite: None,
                register: false,
            })]
        );
        // Verrouillé pendant la requête : ni double envoi, ni saisie.
        s.update(Msg::AuthSubmit);
        s.update(Msg::AuthInput(AuthField::Username, "bob".into()));
        assert_eq!((s.effects.len(), s.auth.username.as_str()), (1, " alice "));
    }

    #[test]
    fn password_is_never_printed_by_debug() {
        let mut s = signed_out();
        fill(&mut s, "alice", "hunter2");
        s.update(Msg::AuthSubmit);
        let dump = format!(
            "{:?} {:?} {:?}",
            s.auth,
            s.effects,
            Msg::AuthInput(AuthField::Password, "x".into())
        );
        assert!(!dump.contains("hunter2"), "{dump}");
        assert!(dump.contains("***"));
    }

    #[test]
    fn failure_unlocks_the_form_and_keeps_the_input() {
        let mut s = signed_out();
        fill(&mut s, "alice", "secret");
        s.update(Msg::AuthSubmit);
        s.update(Msg::AuthFailed("identifiants invalides".into()));
        assert!(!s.auth.busy);
        assert_eq!(s.error.as_deref(), Some("identifiants invalides"));
        assert_eq!(s.auth.password, Masked("secret".into()));
    }

    #[test]
    fn register_checks_confirmation_and_sends_invite() {
        let mut s = signed_out();
        s.update(Msg::AuthToggleMode);
        fill(&mut s, "alice", "secret");
        s.update(Msg::AuthInput(AuthField::Confirm, "autre".into()));
        s.update(Msg::AuthSubmit);
        assert!(s.effects.is_empty() && s.error.is_some());
        s.update(Msg::AuthInput(AuthField::Confirm, "secret".into()));
        s.update(Msg::AuthInput(AuthField::Invite, " code ".into()));
        s.update(Msg::AuthSubmit);
        assert!(matches!(
            s.effects.as_slice(),
            [Effect::Authenticate(r)] if r.register && r.invite.as_deref() == Some("code")
        ));
        // Une invitation saisie puis mode connexion : jamais envoyée.
        let mut s = signed_out();
        s.update(Msg::AuthToggleMode);
        s.update(Msg::AuthInput(AuthField::Invite, "code".into()));
        s.update(Msg::AuthToggleMode);
        fill(&mut s, "alice", "secret");
        s.update(Msg::AuthSubmit);
        assert!(matches!(s.effects.as_slice(), [Effect::Authenticate(r)] if r.invite.is_none()));
    }

    #[test]
    fn logout_forgets_the_session_but_keeps_instance_and_username() {
        let mut s = state();
        s.auth.instance = "chat.exemple.fr".into();
        s.auth.username = "moi".into();
        s.auth.password = Masked("secret".into());
        open(&mut s, 1, 10);
        s.update(Msg::Logout);
        assert_eq!(s.screen, Screen::SignedOut);
        assert!(s.me.is_none() && s.selected_channel.is_none());
        assert!(s.stores.spaces.list().is_empty());
        assert_eq!(
            (s.auth.instance.as_str(), s.auth.username.as_str()),
            ("chat.exemple.fr", "moi")
        );
        assert!(s.auth.password.0.is_empty());
    }

    #[test]
    fn open_first_selects_the_first_space_and_channel() {
        let mut s = state();
        s.open_first();
        assert_eq!(s.selected_space, Some(sf(1)));
        assert_eq!(s.selected_channel, Some(sf(10)));
        assert_eq!(State::new(Stores::new(), None).conversation(), None);
        let mut empty = State::new(Stores::new(), None);
        empty.open_first(); // sans espace : ne plante pas
        assert!(empty.selected_space.is_none());
    }

    // ---- Messages privés ----

    fn dm(id: u64, other: u64, name: &str) -> DmChannel {
        DmChannel {
            id: sf(id),
            name: None,
            is_group: false,
            members: vec![
                bs_core::DmMember {
                    id: sf(7),
                    username: "moi".into(),
                    display_name: None,
                },
                bs_core::DmMember {
                    id: sf(other),
                    username: name.into(),
                    display_name: None,
                },
            ],
            last_activity: 0,
        }
    }
    fn dm_state() -> State {
        let s = state();
        s.stores.dms.upsert(dm(30, 8, "alice"));
        s.stores.dms.upsert(dm(31, 9, "bob"));
        s.stores.messages.upsert(msg(500, 31));
        s
    }

    #[test]
    fn selecting_a_dm_loads_latest_or_marks_read_like_a_channel() {
        let mut s = dm_state();
        s.update(Msg::SelectDm(sf(30)));
        assert!(s.dm_mode);
        assert_eq!(s.conversation(), Some(Conversation::Dm(sf(30))));
        assert_eq!(
            (&s.load, s.effects.clone()),
            (&Load::Loading, vec![Effect::LoadDmLatest(sf(30))])
        );
        s.effects.clear();
        s.update(Msg::SelectDm(sf(31))); // déjà chargé
        assert_eq!(
            (&s.load, s.effects.clone()),
            (&Load::Idle, vec![Effect::MarkRead(sf(31))])
        );
        assert!(s.scroll_to_end);
        s.effects.clear();
        s.update(Msg::SelectDm(sf(99))); // inconnu : ignoré
        assert_eq!(s.selected_dm, Some(sf(31)));
    }

    #[test]
    fn first_page_of_a_dm_scrolls_to_the_end() {
        let mut s = dm_state();
        s.update(Msg::SelectDm(sf(30)));
        s.stores.messages.upsert(msg(600, 30));
        s.update(Msg::PageLoaded {
            channel: sf(30),
            count: 1,
        });
        assert!(s.scroll_to_end && s.load == Load::Idle);
        assert!(s.exhausted.contains(&sf(30)));
    }

    #[test]
    fn send_in_a_dm_queues_a_dm_effect_and_needs_no_channel_permission() {
        let mut s = dm_state();
        s.update(Msg::SelectDm(sf(31)));
        s.effects.clear();
        assert!(s.can_send());
        s.update(Msg::DraftChanged("  salut ".into()));
        s.update(Msg::Send);
        assert_eq!(
            s.effects,
            [Effect::SendDm {
                dm: sf(31),
                content: "salut".into()
            }]
        );
        assert!(s.draft.is_empty());
    }

    #[test]
    fn scrolling_to_the_top_of_a_dm_pages_backwards_and_the_button_does_the_same() {
        let mut s = dm_state();
        s.update(Msg::SelectDm(sf(31)));
        s.effects.clear();
        s.update(Msg::Scrolled { at_top: true });
        assert_eq!(
            (&s.load, s.effects.clone()),
            (&Load::LoadingOlder, vec![Effect::LoadDmOlder(sf(31))])
        );
        s.effects.clear();
        s.update(Msg::PageLoaded {
            channel: sf(31),
            count: PAGE_SIZE as usize,
        });
        assert!(!s.exhausted.contains(&sf(31)));
        s.update(Msg::LoadMore);
        assert_eq!(
            s.effects,
            [Effect::MarkRead(sf(31)), Effect::LoadDmOlder(sf(31))]
        );
    }

    #[test]
    fn leaving_dm_mode_restores_the_channel_conversation() {
        let mut s = dm_state();
        open(&mut s, 1, 10);
        s.update(Msg::SelectDm(sf(31)));
        assert_eq!(s.conversation(), Some(Conversation::Dm(sf(31))));
        s.update(Msg::SelectSpace(sf(1)));
        assert_eq!(s.conversation(), Some(Conversation::Channel(sf(10))));
        s.update(Msg::ShowDms);
        assert_eq!(s.conversation(), Some(Conversation::Dm(sf(31))));
    }

    #[test]
    fn open_dm_with_reuses_an_existing_conversation_or_asks_the_server() {
        let mut s = dm_state();
        s.update(Msg::OpenDmWith(sf(9))); // bob : DM 31 déjà ouvert
        assert_eq!(s.selected_dm, Some(sf(31)));
        s.effects.clear();
        s.update(Msg::OpenDmWith(sf(42)));
        assert_eq!(s.effects, [Effect::OpenDm(sf(42))]);
        s.effects.clear();
        s.update(Msg::OpenDmWith(sf(7))); // soi-même : refusé
        assert!(s.effects.is_empty());
        let created = dm(40, 42, "carol");
        s.stores.dms.upsert(created.clone());
        s.update(Msg::DmOpened(created));
        assert_eq!(s.selected_dm, Some(sf(40)));
    }

    #[test]
    fn author_label_resolves_dm_members_and_falls_back_to_the_id() {
        let s = dm_state();
        assert_eq!(s.author_label(sf(7)), "moi");
        assert_eq!(s.author_label(sf(8)), "alice");
        assert_eq!(s.author_label(sf(1234)), "#1234");
    }

    // ---- Présence et voix ----

    fn voice_channel(id: u64, space: u64) -> Channel {
        Channel {
            kind: ChannelKind::Voice,
            name: "vocal".into(),
            ..chan(id, space)
        }
    }

    #[test]
    fn set_status_queues_only_a_real_change() {
        let mut s = state();
        s.update(Msg::SetStatus(ChosenStatus::Dnd));
        assert_eq!(
            s.effects,
            [Effect::SetStatus {
                me: sf(7),
                status: ChosenStatus::Dnd
            }]
        );
        s.effects.clear();
        s.stores.presence.set(sf(7), UserStatus::Dnd);
        assert_eq!(s.my_status(), UserStatus::Dnd);
        s.update(Msg::SetStatus(ChosenStatus::Dnd)); // déjà ce statut
        assert!(s.effects.is_empty());
        // Sans session : rien à envoyer.
        let mut out = State::signed_out("x");
        out.update(Msg::SetStatus(ChosenStatus::Idle));
        assert!(out.effects.is_empty());
    }

    #[test]
    fn joining_voice_is_refused_without_a_media_engine() {
        let mut s = state();
        s.stores.channels.upsert(voice_channel(12, 1));
        s.update(Msg::JoinVoice(sf(12)));
        assert!(s.effects.is_empty());
        assert!(s.error.as_deref().unwrap().contains("Audio indisponible"));
    }

    #[test]
    fn joining_voice_checks_the_channel_and_connect_permission() {
        let mut s = state();
        s.media_available = true;
        s.stores.channels.upsert(voice_channel(12, 1));
        s.update(Msg::JoinVoice(sf(12)));
        assert_eq!(s.effects, [Effect::JoinVoice(sf(12))]);
        assert!(s.error.is_none());
        s.effects.clear();
        s.update(Msg::JoinVoice(sf(10))); // salon texte
        assert!(s.effects.is_empty() && s.error.is_some());
        // CONNECT refusé (bit 0 absent des permissions effectives).
        s.error = None;
        s.stores.channels.upsert(Channel {
            permissions: Some(0),
            ..voice_channel(13, 1)
        });
        s.update(Msg::JoinVoice(sf(13)));
        assert!(s.effects.is_empty());
        assert!(s
            .error
            .as_deref()
            .unwrap()
            .starts_with("Permission manquante"));
    }

    #[test]
    fn mute_and_deafen_toggles_only_signal_while_in_a_voice_channel() {
        let mut s = state();
        s.update(Msg::ToggleMute);
        assert!(s.voice_wanted.is_muted);
        assert!(s.effects.is_empty(), "hors vocal : état local seulement");
        s.update(Msg::ToggleMute);
        s.stores.voice.join(sf(7), sf(12));
        s.update(Msg::ToggleDeafen); // sourd => muet
        assert!(s.voice_wanted.is_deafened && s.voice_wanted.is_muted);
        s.update(Msg::ToggleMute); // rendre la parole lève la surdité
        assert!(!s.voice_wanted.is_muted && !s.voice_wanted.is_deafened);
        assert_eq!(
            s.effects,
            [
                Effect::VoiceStatus(VoiceFlags {
                    is_muted: true,
                    is_deafened: true,
                    ..Default::default()
                }),
                Effect::VoiceStatus(VoiceFlags::default()),
            ]
        );
    }

    #[test]
    fn leave_voice_requires_being_connected_and_voice_channels_are_not_text_conversations() {
        let mut s = state();
        s.update(Msg::LeaveVoice);
        assert!(s.effects.is_empty());
        s.stores.voice.join(sf(7), sf(12));
        assert_eq!(s.my_voice_channel(), Some(sf(12)));
        s.update(Msg::LeaveVoice);
        assert_eq!(s.effects, [Effect::LeaveVoice]);
        s.stores.channels.upsert(voice_channel(12, 1));
        s.update(Msg::SelectSpace(sf(1)));
        s.update(Msg::SelectChannel(sf(12)));
        assert_eq!(s.selected_channel, None);
    }

    // ---- Invitations, découverte, groupes, bandeaux ----

    #[test]
    fn join_input_accepts_a_code_or_own_link_and_rejects_foreign_or_bad_input() {
        let mut s = state();
        s.update(Msg::JoinInput("  a3f1b2c4 ".into()));
        s.update(Msg::JoinSubmit);
        assert_eq!(s.effects, [Effect::JoinByCode("a3f1b2c4".into())]);
        s.effects.clear();
        s.update(Msg::JoinInput("https://x.org/join/zz99".into())); // notre instance
        s.update(Msg::JoinSubmit);
        assert_eq!(s.effects, [Effect::JoinByCode("zz99".into())]);
        s.effects.clear();
        for bad in [
            "",
            "   ",
            "https://autre.org/join/zz99",
            "code@autre.org",
            "https://x.org/nope",
        ] {
            s.update(Msg::JoinInput(bad.into()));
            s.update(Msg::JoinSubmit);
            assert!(s.effects.is_empty(), "{bad}");
            assert!(s.error.is_some(), "{bad}");
        }
    }

    #[test]
    fn joined_space_opens_with_its_first_text_channel_and_clears_the_input() {
        let mut s = state();
        s.update(Msg::JoinInput("abc".into()));
        s.stores.channels.upsert(Channel {
            kind: ChannelKind::Voice,
            ..chan(3, 2)
        });
        s.stores.channels.upsert(Channel {
            position: 1,
            ..chan(21, 2)
        });
        s.dm_mode = true;
        s.update(Msg::SpaceJoined(sf(2)));
        assert!(!s.dm_mode && s.join_input.is_empty());
        assert_eq!(
            (s.selected_space, s.selected_channel),
            (Some(sf(2)), Some(sf(20)))
        );
        assert_eq!(s.notice.as_deref(), Some("Espace rejoint"));
    }

    #[test]
    fn invite_is_requested_for_the_open_space_only() {
        let mut s = state();
        s.update(Msg::CreateInvite);
        assert!(s.effects.is_empty());
        s.update(Msg::SelectSpace(sf(1)));
        s.update(Msg::CreateInvite);
        assert_eq!(s.effects, [Effect::CreateInvite(sf(1))]);
        s.update(Msg::InviteCreated("abc".into()));
        assert_eq!(s.notice.as_deref(), Some("Code d'invitation : abc"));
        s.update(Msg::DismissNotice);
        assert!(s.notice.is_none());
        s.dm_mode = true;
        s.effects.clear();
        s.update(Msg::CreateInvite);
        assert!(s.effects.is_empty());
    }

    #[test]
    fn explore_loads_searches_and_joins_public_spaces() {
        let mut s = state();
        s.update(Msg::ExploreQuery("x".into())); // sans panneau : ignoré
        assert!(s.explore.is_none());
        s.update(Msg::ShowExplore);
        assert_eq!(s.effects, [Effect::Explore(String::new())]);
        s.effects.clear();
        s.update(Msg::ExploreQuery(" rust ".into()));
        s.update(Msg::ExploreSearch);
        assert_eq!(s.effects, [Effect::Explore("rust".into())]);
        assert!(s.explore.as_ref().unwrap().loading);
        s.update(Msg::ExploreLoaded(vec![]));
        assert!(!s.explore.as_ref().unwrap().loading);
        s.effects.clear();
        s.update(Msg::JoinPublic(sf(9)));
        assert_eq!(s.effects, [Effect::JoinPublic(sf(9))]);
        s.effects.clear();
        s.update(Msg::JoinPublic(sf(2))); // déjà membre : ouvre sans réseau
        assert!(s.explore.is_none());
        assert_eq!(s.selected_space, Some(sf(2)));
        assert_eq!(
            s.effects,
            [Effect::LoadLatest(sf(20))],
            "seul l'historique du canal est chargé"
        );
    }

    fn friend(id: u64) -> bs_protocol::FriendWire {
        serde_json::from_value(serde_json::json!({
            "id":id.to_string(),"username":format!("f{id}"),"status":"online","addedAt":1
        }))
        .unwrap()
    }

    #[test]
    fn group_needs_two_to_nine_friends() {
        let mut s = state();
        s.stores
            .social
            .replace_friends(&(10..=21).map(friend).collect::<Vec<_>>());
        s.update(Msg::GroupToggle(sf(10))); // hors mode groupe : ignoré
        assert!(s.group_pick.is_none());
        s.update(Msg::GroupStart);
        assert!(s.dm_mode);
        s.update(Msg::GroupToggle(sf(10)));
        s.update(Msg::GroupCreate);
        assert!(s.effects.is_empty() && s.error.is_some(), "un seul ami");
        s.update(Msg::GroupToggle(sf(11)));
        s.update(Msg::GroupToggle(sf(10))); // retire
        s.update(Msg::GroupToggle(sf(10))); // remet : l'ordre suit les clics
        s.update(Msg::GroupToggle(sf(99))); // pas un ami : ignoré
        assert_eq!(s.group_pick, Some(vec![sf(11), sf(10)]));
        s.update(Msg::GroupCreate);
        assert_eq!(s.effects, [Effect::CreateGroup(vec![sf(11), sf(10)])]);
        s.effects.clear();
        for i in 12..=21 {
            s.update(Msg::GroupToggle(sf(i)));
        }
        assert_eq!(s.group_pick.as_ref().unwrap().len(), GROUP_MAX, "plafonné");
        s.update(Msg::GroupCancel);
        assert!(s.group_pick.is_none());
    }

    #[test]
    fn created_group_is_selected_and_ends_the_selection() {
        let mut s = dm_state();
        s.update(Msg::GroupStart);
        let g = DmChannel {
            is_group: true,
            ..dm(60, 8, "x")
        };
        s.stores.dms.upsert(g.clone());
        s.update(Msg::DmOpened(g));
        assert_eq!((s.group_pick.clone(), s.selected_dm), (None, Some(sf(60))));
    }

    fn alert(conv: u64, dm: bool, msg: u64) -> bs_core::Alert {
        bs_core::Alert {
            conversation: sf(conv),
            is_dm: dm,
            message: sf(msg),
            author: sf(8),
            preview: "yo".into(),
        }
    }

    #[test]
    fn alerts_become_toasts_except_for_the_open_conversation() {
        let mut s = dm_state();
        s.update(Msg::SelectDm(sf(31)));
        s.stores.alerts.push(alert(31, true, 1)); // conversation ouverte : ignorée
        s.stores.alerts.push(alert(30, true, 2));
        s.update(Msg::Tick);
        assert_eq!(s.toasts.len(), 1);
        assert_eq!(s.toasts[0].text, "#8 : yo".replace("#8", "alice"));
        for i in 0..5 {
            s.stores.alerts.push(alert(30, true, 10 + i));
        }
        s.update(Msg::Tick);
        assert_eq!(s.toasts.len(), crate::state::MAX_TOASTS);
        assert_eq!(
            s.toasts.last().unwrap().message,
            sf(14),
            "les plus récentes restent"
        );
    }

    #[test]
    fn opening_a_toast_selects_the_dm_or_jumps_to_the_channel_message() {
        let mut s = dm_state();
        s.stores.alerts.push(alert(30, true, 2));
        s.stores.alerts.push(alert(10, false, 100));
        s.update(Msg::Tick);
        assert_eq!(s.toasts.len(), 2);
        s.update(Msg::OpenToast(0));
        assert_eq!((s.dm_mode, s.selected_dm), (true, Some(sf(30))));
        assert_eq!(s.toasts.len(), 1);
        s.update(Msg::OpenToast(0)); // message 100 déjà chargé : saut direct
        assert_eq!(
            (s.dm_mode, s.selected_channel, s.highlight),
            (false, Some(sf(10)), Some(sf(100)))
        );
        assert!(s.toasts.is_empty());
        s.update(Msg::OpenToast(3)); // indice invalide : sans effet
        s.stores.alerts.push(alert(10, false, 100));
        s.update(Msg::Tick);
        s.update(Msg::DismissToasts);
        assert!(s.toasts.is_empty());
    }
}
