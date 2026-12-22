//! Vue Iced : connexion, barre latérale (espaces, canaux, DM), liste de messages, composer.
use crate::{
    state::{
        AuthField, Conversation, Effect, Load, Msg, Screen, SessionSlot, State, GROUP_MAX,
        GROUP_MIN,
    },
    time::format_ms,
};
use bs_core::{Backend, Connector, Credentials, Session, Stores};
use bs_protocol::{ChosenStatus, Secret, Snowflake, UserStatus};
use iced::{
    widget::{button, column, container, row, scrollable, text, text_input, Column},
    Element, Length, Task,
};
use std::{sync::Arc, time::Duration};

/// Fréquence de rafraîchissement (les stores sont alimentés hors UI par le WS).
const TICK: Duration = Duration::from_millis(250);

/// État Iced : état pur + ports réseau.
pub struct App {
    pub state: State,
    /// Port réseau de la session ouverte (`None` : écran de connexion).
    pub backend: Option<Arc<dyn Backend>>,
    /// Port d'authentification (`None` : l'écran de connexion ne peut pas aboutir).
    pub connector: Option<Arc<dyn Connector>>,
    /// Ferme la connexion WS de la session ouverte.
    shutdown: Option<Arc<dyn Fn() + Send + Sync>>,
}

impl App {
    /// Démarre sur une session déjà ouverte.
    pub fn signed_in(state: State, backend: Arc<dyn Backend>) -> Self {
        Self {
            state,
            backend: Some(backend),
            connector: None,
            shutdown: None,
        }
    }

    /// Démarre sur l'écran de connexion ; `instance` préremplit le champ.
    pub fn signed_out(connector: Arc<dyn Connector>, instance: &str) -> Self {
        Self {
            state: State::signed_out(instance),
            backend: None,
            connector: Some(connector),
            shutdown: None,
        }
    }

    /// Ferme la connexion WS en cours, le cas échéant.
    fn close_session(&mut self) {
        self.backend = None;
        if let Some(f) = self.shutdown.take() {
            f();
        }
    }

    /// Remplace l'état par celui de la nouvelle session.
    fn install(&mut self, s: Session) {
        self.close_session();
        // Instance et nom survivent à la session (préremplissent l'écran après déconnexion) ;
        // le mot de passe, lui, disparaît avec l'ancien état.
        let (instance, username) = (
            std::mem::take(&mut self.state.auth.instance),
            std::mem::take(&mut self.state.auth.username),
        );
        self.state = State::new(s.stores, Some(s.auth));
        self.state.auth.instance = instance;
        self.state.auth.username = username;
        self.state.media_available = s.backend.media_available();
        self.backend = Some(s.backend);
        self.shutdown = Some(s.shutdown);
        self.state.open_first();
    }
}

impl Drop for App {
    fn drop(&mut self) {
        self.close_session();
    }
}

/// Lance la fenêtre. Bloque jusqu'à sa fermeture. Doit être appelé depuis un
/// contexte qui n'est pas lui-même un runtime tokio actif (Iced crée le sien).
pub fn run(app: App) -> iced::Result {
    // `boot` est un `Fn` mais ne s'exécute qu'une fois.
    let cell = std::sync::Mutex::new(Some(app));
    iced::application(
        move || cell.lock().unwrap().take().expect("boot appelé une fois"),
        update,
        app_view,
    )
    .subscription(|_| iced::time::every(TICK).map(|_| Msg::Tick))
    .title("Backspace")
    .run()
}

fn app_view(app: &App) -> Element<'_, Msg> {
    view(&app.state)
}

pub fn update(app: &mut App, msg: Msg) -> Task<Msg> {
    match msg {
        Msg::LoggedIn(slot) => {
            if let Some(s) = slot.take() {
                app.install(s);
            }
        }
        Msg::Logout => {
            app.close_session();
            app.state.update(Msg::Logout);
        }
        m => app.state.update(m),
    }
    let mut tasks = Vec::new();
    if std::mem::take(&mut app.state.scroll_to_highlight) {
        if let Some(y) = highlight_position(&app.state) {
            tasks.push(snap_messages(y));
        }
    } else if std::mem::take(&mut app.state.scroll_to_end) {
        tasks.push(snap_messages(1.0));
    }
    for effect in std::mem::take(&mut app.state.effects) {
        if let Effect::Authenticate(req) = effect {
            match &app.connector {
                Some(c) => {
                    let creds = Credentials {
                        instance: req.instance,
                        username: req.username,
                        password: Secret::new(req.password.0),
                        invite: req.invite,
                    };
                    let fut = if req.register {
                        c.register(creds)
                    } else {
                        c.login(creds)
                    };
                    tasks.push(Task::perform(fut, |r| match r {
                        Ok(s) => Msg::LoggedIn(SessionSlot::new(s)),
                        Err(e) => Msg::AuthFailed(e),
                    }));
                }
                None => app.state.update(Msg::AuthFailed(
                    "connexion indisponible dans cette configuration".into(),
                )),
            }
            continue;
        }
        let Some(backend) = app.backend.clone() else {
            continue;
        };
        match effect {
            Effect::MarkRead(c) => {
                if let Some(m) = app.state.stores.messages.latest_id(c) {
                    backend.ack(c, m);
                }
            }
            e => tasks.push(Task::perform(
                execute(e, app.state.stores.clone(), backend),
                |m| m,
            )),
        }
    }
    Task::batch(tasks)
}

fn snap_messages(y: f32) -> Task<Msg> {
    iced::widget::operation::snap_to(
        messages_id(),
        iced::widget::operation::RelativeOffset {
            x: None,
            y: Some(y),
        },
    )
}

/// Exécute une action réseau et met à jour les stores ; renvoie le message de résultat.
/// (`MarkRead` et `Authenticate` sont traités de façon synchrone dans `update`.)
pub async fn execute(effect: Effect, stores: Stores, backend: Arc<dyn Backend>) -> Msg {
    async fn page(
        channel: Snowflake,
        before: Option<Snowflake>,
        dm: bool,
        stores: &Stores,
        backend: &Arc<dyn Backend>,
    ) -> Msg {
        let r = if dm {
            backend.load_dm_messages(channel, before).await
        } else {
            backend.load_messages(channel, before).await
        };
        match r {
            Ok(v) => {
                let count = v.len();
                for m in v {
                    stores.messages.upsert(m);
                }
                Msg::PageLoaded { channel, count }
            }
            Err(e) => Msg::Failed(e),
        }
    }
    match effect {
        Effect::SendMessage { channel, content } => {
            match backend.send_message(channel, content.clone()).await {
                Ok(m) => {
                    stores.messages.upsert(m);
                    Msg::Sent
                }
                Err(error) => Msg::SendFailed { content, error },
            }
        }
        Effect::SendDm { dm, content } => {
            match backend.send_dm_message(dm, content.clone()).await {
                Ok(m) => {
                    stores.dms.touch(dm, m.created_at);
                    stores.messages.upsert(m);
                    Msg::Sent
                }
                Err(error) => Msg::SendFailed { content, error },
            }
        }
        Effect::LoadLatest(c) => page(c, None, false, &stores, &backend).await,
        Effect::LoadOlder(c) => {
            let before = stores.messages.oldest_id(c);
            page(c, before, false, &stores, &backend).await
        }
        Effect::LoadDmLatest(c) => page(c, None, true, &stores, &backend).await,
        Effect::LoadDmOlder(c) => {
            let before = stores.messages.oldest_id(c);
            page(c, before, true, &stores, &backend).await
        }
        Effect::OpenDm(user) => match backend.open_dm(user).await {
            Ok(d) => {
                stores.dms.upsert(d.clone());
                Msg::DmOpened(d)
            }
            Err(e) => Msg::Failed(e),
        },
        Effect::LoadAround { channel, message } => {
            match backend.load_around(channel, message).await {
                Ok(v) => {
                    stores.messages.replace_channel(channel, v);
                    Msg::JumpLoaded { channel, message }
                }
                Err(e) => Msg::Failed(e),
            }
        }
        Effect::MarkRead(c) => {
            if let Some(m) = stores.messages.latest_id(c) {
                backend.ack(c, m);
            }
            Msg::Sent
        }
        Effect::SetStatus { me, status } => match backend.set_status(status).await {
            Ok(()) => {
                // Le serveur ne renvoie pas forcément `presence_update` à l'émetteur.
                stores.presence.set(me, status.into());
                Msg::Done
            }
            Err(e) => Msg::Failed(e),
        },
        Effect::JoinVoice(ch) => match bs_core::join_event(&stores.channels, ch) {
            Ok(ev) => signal(&backend, ev),
            Err(e) => Msg::Failed(format!("{e:?}")),
        },
        Effect::LeaveVoice => signal(&backend, bs_core::leave_event()),
        Effect::VoiceStatus(f) => signal(&backend, bs_core::status_event(f)),
        Effect::CreateInvite(space) => match backend.create_invite(space).await {
            Ok(code) => Msg::InviteCreated(code),
            Err(e) => Msg::Failed(e),
        },
        Effect::JoinByCode(code) => joined(backend.join_by_code(code).await, &stores),
        Effect::JoinPublic(space) => joined(backend.public_join(space).await, &stores),
        Effect::Explore(q) => match backend.explore(q).await {
            Ok(v) => Msg::ExploreLoaded(v),
            Err(e) => Msg::Failed(e),
        },
        Effect::CreateGroup(users) => match backend.create_group_dm(users).await {
            Ok(d) => {
                stores.dms.upsert(d.clone());
                Msg::DmOpened(d)
            }
            Err(e) => Msg::Failed(e),
        },
        Effect::Authenticate(_) => Msg::Failed("authentification non exécutable ici".into()),
    }
}

/// Insère l'espace rejoint (et ses canaux) dans les stores.
fn joined(r: Result<bs_protocol::SpaceWire, String>, stores: &Stores) -> Msg {
    match r {
        Ok(w) => match w.id.parse::<Snowflake>() {
            Ok(id) if stores.ingest_space(&w) == 0 || stores.spaces.contains(id) => {
                Msg::SpaceJoined(id)
            }
            _ => Msg::Failed("espace invalide (identifiant non numérique)".into()),
        },
        Err(e) => Msg::Failed(e),
    }
}

fn signal(backend: &Arc<dyn Backend>, ev: bs_protocol::ClientEvent) -> Msg {
    match backend.send_event(ev) {
        Ok(()) => Msg::Done,
        Err(e) => Msg::Failed(e),
    }
}

fn messages_id() -> iced::widget::Id {
    iced::widget::Id::new("messages")
}

/// Position relative du message mis en évidence dans la liste affichée.
fn highlight_position(state: &State) -> Option<f32> {
    let (channel, target) = (state.selected_channel?, state.highlight?);
    let list = state.stores.messages.list_by_channel(channel);
    let i = list.iter().position(|m| m.id == target)?;
    Some(bs_core::relative_position(i, list.len()))
}

pub fn view(state: &State) -> Element<'_, Msg> {
    match state.screen {
        Screen::SignedOut => login_view(state),
        Screen::Chat => chat_view(state),
    }
}

fn login_view<'a>(state: &'a State) -> Element<'a, Msg> {
    let f = &state.auth;
    let input = |label: &'static str, value: &'a str, field: AuthField| {
        auth_input(label, value, field, f.busy)
    };
    let mut form = Column::new().spacing(10).width(360);
    form = form
        .push(text("Backspace").size(28))
        .push(text(if f.register {
            "Créer un compte"
        } else {
            "Se connecter"
        }))
        .push(input(
            "Instance (ex. chat.exemple.fr)",
            &f.instance,
            AuthField::Instance,
        ))
        .push(input("Nom d'utilisateur", &f.username, AuthField::Username));
    let mut pw = input("Mot de passe", &f.password.0, AuthField::Password).secure(true);
    if !f.register {
        pw = on_enter(pw, f.busy);
    }
    form = form.push(pw);
    if f.register {
        form = form
            .push(on_enter(
                input(
                    "Confirmer le mot de passe",
                    &f.confirm.0,
                    AuthField::Confirm,
                )
                .secure(true),
                f.busy,
            ))
            .push(input(
                "Code d'invitation (facultatif)",
                &f.invite,
                AuthField::Invite,
            ));
    }
    if let Some(err) = &state.error {
        form = form.push(text(err.clone()).style(text::danger));
    }
    let label = match (f.busy, f.register) {
        (true, _) => "Connexion…",
        (false, true) => "Créer le compte",
        (false, false) => "Se connecter",
    };
    form = form
        .push(button(label).width(Length::Fill).on_press_maybe((!f.busy).then_some(Msg::AuthSubmit)))
        .push(
            button(text(if f.register {
                "J'ai déjà un compte"
            } else {
                "Créer un compte"
            }))
            .style(button::text)
            .on_press_maybe((!f.busy).then_some(Msg::AuthToggleMode)),
        )
        .push(
            text("La session n'est pas conservée : le jeton reste en mémoire et disparaît à la fermeture.")
                .size(12),
        );
    container(form)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .center_y(Length::Fill)
        .into()
}

/// Champ du formulaire ; verrouillé (sans `on_input`) pendant une requête.
fn auth_input<'a>(
    label: &'static str,
    value: &'a str,
    field: AuthField,
    busy: bool,
) -> text_input::TextInput<'a, Msg> {
    let t = text_input(label, value);
    if busy {
        t
    } else {
        t.on_input(move |v| Msg::AuthInput(field, v))
    }
}

fn on_enter(t: text_input::TextInput<'_, Msg>, busy: bool) -> text_input::TextInput<'_, Msg> {
    if busy {
        t
    } else {
        t.on_submit(Msg::AuthSubmit)
    }
}

fn unread_suffix(state: &State, id: Snowflake) -> String {
    match state.stores.unread.count(id) {
        0 => String::new(),
        n if n >= 100 => " (99+)".into(), // plafond serveur
        n => format!(" ({n})"),
    }
}

fn sidebar(state: &State) -> Element<'_, Msg> {
    let mut sidebar = Column::new().spacing(4).padding(8).width(220);
    if let Some(a) = &state.me {
        sidebar = sidebar.push(
            row![
                text(a.user.username.clone()).width(Length::Fill),
                button("Déconnexion").on_press(Msg::Logout)
            ]
            .spacing(4),
        );
    }
    if state.me.is_some() {
        let me = state.my_status();
        let mut st = row![].spacing(2);
        for (label, chosen) in [
            ("En ligne", ChosenStatus::Online),
            ("Absent", ChosenStatus::Idle),
            ("NPD", ChosenStatus::Dnd),
        ] {
            let current = me == UserStatus::from(chosen);
            st = st.push(
                button(text(format!("{}{label}", if current { "▸ " } else { "" })).size(11))
                    .padding(3)
                    .on_press(Msg::SetStatus(chosen)),
            );
        }
        sidebar = sidebar.push(st);
    }
    let dm_unread = state
        .stores
        .dms
        .list()
        .iter()
        .any(|d| state.stores.unread.is_unread(d.id));
    sidebar = sidebar.push(
        button(text(format!(
            "{}✉ Messages privés{}",
            if state.dm_mode { "▸ " } else { "" },
            if dm_unread { " •" } else { "" }
        )))
        .width(Length::Fill)
        .on_press(Msg::ShowDms),
    );
    sidebar = sidebar.push(text("Espaces").size(14));
    for sp in state.stores.spaces.list() {
        let selected = !state.dm_mode && state.selected_space == Some(sp.id);
        let mark = if selected { "▸ " } else { "" };
        let dot = if space_unread(state, sp.id) {
            " •"
        } else {
            ""
        };
        sidebar = sidebar.push(
            button(text(format!("{mark}{}{dot}", sp.name)))
                .width(Length::Fill)
                .on_press(Msg::SelectSpace(sp.id)),
        );
    }
    sidebar = sidebar.push(
        row![
            text_input("Code ou lien d'invitation", &state.join_input)
                .on_input(Msg::JoinInput)
                .on_submit(Msg::JoinSubmit)
                .size(12)
                .width(Length::Fill),
            button(text("Rejoindre").size(12))
                .padding(4)
                .on_press_maybe((!state.join_input.trim().is_empty()).then_some(Msg::JoinSubmit)),
        ]
        .spacing(2),
    );
    sidebar = sidebar.push(
        button(text(format!(
            "{}Explorer les espaces",
            if state.explore.is_some() { "▸ " } else { "" }
        )))
        .width(Length::Fill)
        .on_press(Msg::ShowExplore),
    );
    if state.dm_mode {
        sidebar = sidebar.push(text("Conversations").size(14));
        let me = state.my_id();
        let dms = state.stores.dms.list();
        if dms.is_empty() {
            sidebar = sidebar.push(text("Aucune conversation").size(12));
        }
        for d in dms {
            let mark = if state.selected_dm == Some(d.id) {
                "▸ "
            } else {
                ""
            };
            sidebar = sidebar.push(
                button(text(format!(
                    "{mark}{}{}",
                    d.title(me),
                    unread_suffix(state, d.id)
                )))
                .width(Length::Fill)
                .on_press(Msg::SelectDm(d.id)),
            );
        }
        if let Some(pick) = &state.group_pick {
            sidebar = sidebar.push(text("Nouveau groupe : choisissez des amis").size(14));
            for f in state.stores.social.friends() {
                let on = pick.contains(&f.id);
                let name = f
                    .display_name
                    .filter(|n| !n.is_empty())
                    .unwrap_or(f.username);
                sidebar = sidebar.push(
                    button(text(format!("{} {name}", if on { "[x]" } else { "[ ]" })))
                        .width(Length::Fill)
                        .on_press(Msg::GroupToggle(f.id)),
                );
            }
            let ok = (GROUP_MIN..=GROUP_MAX).contains(&pick.len());
            sidebar = sidebar.push(
                row![
                    button(text(format!("Créer ({})", pick.len())).size(12))
                        .on_press_maybe(ok.then_some(Msg::GroupCreate)),
                    button(text("Annuler").size(12)).on_press(Msg::GroupCancel),
                ]
                .spacing(4),
            );
        } else {
            sidebar = sidebar.push(
                button(text("Nouveau groupe").size(12))
                    .padding(4)
                    .on_press(Msg::GroupStart),
            );
            let friends: Vec<_> = state
                .stores
                .social
                .friends()
                .into_iter()
                .filter(|f| state.stores.dms.one_on_one_with(f.id).is_none())
                .collect();
            if !friends.is_empty() {
                sidebar = sidebar.push(text("Nouveau message à…").size(14));
                for f in friends {
                    let name = f
                        .display_name
                        .filter(|n| !n.is_empty())
                        .unwrap_or(f.username);
                    sidebar = sidebar.push(
                        button(text(format!(
                            "{}{name}",
                            status_mark(state.stores.presence.status(f.id))
                        )))
                        .width(Length::Fill)
                        .on_press(Msg::OpenDmWith(f.id)),
                    );
                }
            }
        }
    } else if let Some(space) = state.selected_space {
        sidebar = sidebar.push(
            row![
                text("Canaux").size(14).width(Length::Fill),
                button(text("Inviter").size(12))
                    .padding(4)
                    .on_press(Msg::CreateInvite)
            ]
            .spacing(4),
        );
        for ch in state.stores.channels.list_by_space(space) {
            if ch.kind == bs_core::ChannelKind::Voice {
                sidebar = voice_channel(state, sidebar, &ch);
                continue;
            }
            let mark = if state.selected_channel == Some(ch.id) {
                "▸ "
            } else {
                ""
            };
            sidebar = sidebar.push(
                button(text(format!(
                    "{mark}# {}{}",
                    ch.name,
                    unread_suffix(state, ch.id)
                )))
                .width(Length::Fill)
                .on_press(Msg::SelectChannel(ch.id)),
            );
        }
    }
    scrollable(sidebar).height(Length::Fill).into()
}

/// Pastille de présence ; `offline` : cercle vide.
fn status_mark(s: UserStatus) -> &'static str {
    match s {
        UserStatus::Online => "● ",
        UserStatus::Idle => "◐ ",
        UserStatus::Dnd => "⊘ ",
        UserStatus::Offline => "○ ",
    }
}

/// Salon vocal : participants (états du serveur) et, si l'on y est, les commandes.
/// Le bouton de connexion est inerte sans moteur audio (`State::join_voice` explique pourquoi).
fn voice_channel<'a>(
    state: &'a State,
    mut sidebar: Column<'a, Msg>,
    ch: &bs_core::Channel,
) -> Column<'a, Msg> {
    let users = state.stores.voice.channel_users(ch.id);
    let here = state.my_voice_channel() == Some(ch.id);
    let count = if users.is_empty() {
        String::new()
    } else {
        format!(" ({})", users.len())
    };
    sidebar = sidebar.push(
        button(text(format!(
            "{}♪ {}{count}",
            if here { "▸ " } else { "" },
            ch.name
        )))
        .width(Length::Fill)
        .on_press_maybe((!here).then_some(Msg::JoinVoice(ch.id))),
    );
    for u in &users {
        let flags = match (u.deafened, u.muted) {
            (true, _) => " (sourd)",
            (false, true) => " (muet)",
            _ => "",
        };
        sidebar =
            sidebar.push(text(format!("    {}{flags}", state.author_label(u.user_id))).size(12));
    }
    if here {
        let w = state.voice_wanted;
        sidebar = sidebar.push(
            row![
                button(text(if w.is_muted { "Muet ✓" } else { "Muet" }).size(11))
                    .padding(3)
                    .on_press(Msg::ToggleMute),
                button(text(if w.is_deafened { "Sourd ✓" } else { "Sourd" }).size(11))
                    .padding(3)
                    .on_press(Msg::ToggleDeafen),
                button(text("Quitter").size(11))
                    .padding(3)
                    .on_press(Msg::LeaveVoice),
            ]
            .spacing(2),
        );
    }
    sidebar
}

fn chat_view(state: &State) -> Element<'_, Msg> {
    let mut main = Column::new()
        .spacing(8)
        .padding(8)
        .width(Length::Fill)
        .height(Length::Fill);
    if let Some(err) = &state.error {
        main = main.push(
            row![
                text(format!("Erreur : {err}")).width(Length::Fill),
                button("Fermer").on_press(Msg::DismissError)
            ]
            .spacing(8),
        );
    }
    if let Some(n) = &state.notice {
        main = main.push(
            row![
                text(n.clone()).width(Length::Fill),
                button("Fermer").on_press(Msg::DismissNotice)
            ]
            .spacing(8),
        );
    }
    for (i, t) in state.toasts.iter().enumerate() {
        main = main.push(
            row![
                text(format!("Nouveau message — {}", t.text)).width(Length::Fill),
                button(text("Ouvrir").size(12)).on_press(Msg::OpenToast(i)),
            ]
            .spacing(8),
        );
    }
    if state.toasts.len() > 1 {
        main = main.push(button(text("Tout fermer").size(12)).on_press(Msg::DismissToasts));
    }
    if let Some(e) = &state.explore {
        main = main.push(explore_panel(e));
        return row![sidebar(state), container(main).width(Length::Fill)].into();
    }
    if let Some(title) = conversation_title(state) {
        main = main.push(text(title).size(18));
    }
    main = main.push(messages(state));
    let composer: Element<'_, Msg> = if state.conversation().is_none() {
        text("").into()
    } else if !state.can_send() {
        // SEND_MESSAGES absent (override ou rôle) : composer masqué.
        text("Vous n'avez pas la permission d'écrire dans ce canal").into()
    } else {
        row![
            text_input("Écrire un message…", &state.draft)
                .on_input(Msg::DraftChanged)
                .on_submit(Msg::Send)
                .width(Length::Fill),
            button("Envoyer").on_press_maybe(
                (state.can_send() && !state.draft.trim().is_empty()).then_some(Msg::Send)
            ),
        ]
        .spacing(8)
        .into()
    };
    main = main.push(composer);
    row![sidebar(state), container(main).width(Length::Fill)].into()
}

fn explore_panel(e: &crate::state::Explore) -> Element<'_, Msg> {
    let mut col = Column::new().spacing(6).width(Length::Fill);
    col = col.push(text("Explorer les espaces").size(18)).push(
        row![
            text_input("Rechercher…", &e.query)
                .on_input(Msg::ExploreQuery)
                .on_submit(Msg::ExploreSearch)
                .width(Length::Fill),
            button("Rechercher").on_press(Msg::ExploreSearch),
        ]
        .spacing(8),
    );
    if e.loading {
        col = col.push(text("Chargement…"));
    } else if e.results.is_empty() {
        col = col.push(text("Aucun espace public"));
    }
    for r in &e.results {
        let action: Element<'_, Msg> = if r.joined {
            button("Ouvrir").on_press(Msg::JoinPublic(r.id)).into()
        } else if r.visibility == "public" {
            button("Rejoindre").on_press(Msg::JoinPublic(r.id)).into()
        } else {
            text("sur demande").size(12).into() // la demande d'accès n'est pas gérée
        };
        col = col.push(
            row![
                text(format!("{} — {} membre(s)", r.name, r.members)).width(Length::Fill),
                action
            ]
            .spacing(8),
        );
    }
    scrollable(col).height(Length::Fill).into()
}

fn conversation_title(state: &State) -> Option<String> {
    match state.conversation()? {
        Conversation::Channel(c) => Some(format!("# {}", state.stores.channels.get(c)?.name)),
        Conversation::Dm(d) => Some(state.stores.dms.get(d)?.title(state.my_id())),
    }
}

fn space_unread(state: &State, space: Snowflake) -> bool {
    state
        .stores
        .channels
        .list_by_space(space)
        .iter()
        .any(|c| state.stores.unread.is_unread(c.id))
}

fn messages(state: &State) -> Element<'_, Msg> {
    let Some(conv) = state.conversation() else {
        return text(if state.dm_mode {
            "Sélectionnez une conversation"
        } else {
            "Sélectionnez un canal"
        })
        .into();
    };
    let channel = conv.id();
    if state.load == Load::Loading {
        return text("Chargement…").into();
    }
    let list = state.stores.messages.list_by_channel(channel);
    if list.is_empty() {
        return text("Aucun message").into();
    }
    let mut col = Column::new().spacing(6).width(Length::Fill);
    if state.load == Load::LoadingOlder {
        col = col.push(text("Chargement des messages plus anciens…").size(12));
    } else if !state.exhausted.contains(&channel) {
        col = col.push(
            button(text("Charger les messages plus anciens").size(12))
                .style(button::text)
                .on_press(Msg::LoadMore),
        );
    }
    for m in list {
        let edited = if m.edited_at.is_some() {
            " (modifié)"
        } else {
            ""
        };
        let mark = if state.highlight == Some(m.id) {
            "▶ "
        } else {
            ""
        };
        let when = format!(" — {}{edited}", format_ms(m.created_at));
        let header: Element<'_, Msg> = if m.is_system {
            text(format!("{mark}Système{when}")).size(12).into()
        } else {
            let author = text(format!("{mark}{}", state.author_label(m.user_id))).size(12);
            // Cliquer sur un auteur ouvre un DM (pas déjà dans un DM, ni avec soi-même).
            if matches!(conv, Conversation::Channel(_)) && Some(m.user_id) != state.my_id() {
                row![
                    button(author)
                        .style(button::text)
                        .padding(0)
                        .on_press(Msg::OpenDmWith(m.user_id)),
                    text(when).size(12)
                ]
                .into()
            } else {
                text(format!("{mark}{}{when}", state.author_label(m.user_id)))
                    .size(12)
                    .into()
            }
        };
        col = col.push(column![header, text(m.content.unwrap_or_default())]);
    }
    scrollable(col)
        .id(messages_id())
        .height(Length::Fill)
        .on_scroll(|v| Msg::Scrolled {
            at_top: v.absolute_offset().y <= 0.0,
        })
        .into()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::state::{AuthField, Screen};
    use bs_core::{BoxFut, DmChannel, DmMember, Message};
    use bs_core::{Credentials, Session};
    use bs_protocol::{ChosenStatus, Secret};
    use std::sync::Mutex;

    fn sf(n: u64) -> Snowflake {
        Snowflake::parse(&n.to_string()).unwrap()
    }
    fn msg(id: u64, ch: u64) -> Message {
        Message {
            id: sf(id),
            channel_id: sf(ch),
            user_id: sf(1),
            content: Some("x".into()),
            created_at: 0,
            edited_at: None,
            is_system: false,
            embeds: vec![],
        }
    }

    #[derive(Default)]
    struct Fake {
        fail: bool,
        media: bool,
        page: Vec<Message>,
        calls: Mutex<Vec<String>>,
    }
    impl Backend for Fake {
        fn send_message(&self, c: Snowflake, content: String) -> BoxFut<Result<Message, String>> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("send {c} {content}"));
            let r = if self.fail {
                Err("refusé".to_string())
            } else {
                Ok(msg(50, c.as_u64()))
            };
            Box::pin(async move { r })
        }
        fn load_messages(
            &self,
            c: Snowflake,
            before: Option<Snowflake>,
        ) -> BoxFut<Result<Vec<Message>, String>> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("load {c} {before:?}"));
            let r = if self.fail {
                Err("réseau".to_string())
            } else {
                Ok(self.page.clone())
            };
            Box::pin(async move { r })
        }
        fn load_around(&self, c: Snowflake, m: Snowflake) -> BoxFut<Result<Vec<Message>, String>> {
            self.calls.lock().unwrap().push(format!("around {c} {m}"));
            let r = if self.fail {
                Err("boom".to_string())
            } else {
                Ok(self.page.clone())
            };
            Box::pin(async move { r })
        }
        fn send_dm_message(
            &self,
            d: Snowflake,
            content: String,
        ) -> BoxFut<Result<Message, String>> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("dm-send {d} {content}"));
            let r = if self.fail {
                Err("refusé".to_string())
            } else {
                Ok(Message {
                    created_at: 900,
                    ..msg(51, d.as_u64())
                })
            };
            Box::pin(async move { r })
        }
        fn load_dm_messages(
            &self,
            d: Snowflake,
            before: Option<Snowflake>,
        ) -> BoxFut<Result<Vec<Message>, String>> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("dm-load {d} {before:?}"));
            let r = if self.fail {
                Err("réseau".to_string())
            } else {
                Ok(self.page.clone())
            };
            Box::pin(async move { r })
        }
        fn open_dm(&self, user: Snowflake) -> BoxFut<Result<DmChannel, String>> {
            self.calls.lock().unwrap().push(format!("open-dm {user}"));
            let r = if self.fail {
                Err("introuvable".to_string())
            } else {
                Ok(DmChannel {
                    id: sf(70),
                    name: None,
                    is_group: false,
                    members: vec![DmMember {
                        id: user,
                        username: "alice".into(),
                        display_name: None,
                    }],
                    last_activity: 0,
                })
            };
            Box::pin(async move { r })
        }
        fn create_invite(&self, space: Snowflake) -> BoxFut<Result<String, String>> {
            self.calls.lock().unwrap().push(format!("invite {space}"));
            let r = if self.fail {
                Err("refusé".to_string())
            } else {
                Ok("abc123".to_string())
            };
            Box::pin(async move { r })
        }
        fn join_by_code(&self, code: String) -> BoxFut<Result<bs_protocol::SpaceWire, String>> {
            self.calls.lock().unwrap().push(format!("join {code}"));
            let r = if self.fail {
                Err("code invalide".to_string())
            } else {
                Ok(space_wire("5"))
            };
            Box::pin(async move { r })
        }
        fn public_join(&self, space: Snowflake) -> BoxFut<Result<bs_protocol::SpaceWire, String>> {
            self.calls.lock().unwrap().push(format!("public {space}"));
            let r = if self.fail {
                Err("refusé".to_string())
            } else {
                Ok(space_wire(&space.to_string()))
            };
            Box::pin(async move { r })
        }
        fn explore(&self, q: String) -> BoxFut<Result<Vec<bs_core::ExploreEntry>, String>> {
            self.calls.lock().unwrap().push(format!("explore {q}"));
            let r = if self.fail {
                Err("réseau".to_string())
            } else {
                Ok(vec![bs_core::ExploreEntry {
                    id: sf(5),
                    name: "pub".into(),
                    members: 3,
                    visibility: "public".into(),
                    joined: false,
                }])
            };
            Box::pin(async move { r })
        }
        fn create_group_dm(&self, users: Vec<Snowflake>) -> BoxFut<Result<DmChannel, String>> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("group {}", users.len()));
            let r = if self.fail {
                Err("amitié requise".to_string())
            } else {
                Ok(DmChannel {
                    id: sf(80),
                    name: None,
                    is_group: true,
                    members: vec![],
                    last_activity: 0,
                })
            };
            Box::pin(async move { r })
        }
        fn set_status(&self, st: ChosenStatus) -> BoxFut<Result<(), String>> {
            self.calls.lock().unwrap().push(format!("status {st:?}"));
            let r = if self.fail {
                Err("refusé".to_string())
            } else {
                Ok(())
            };
            Box::pin(async move { r })
        }
        fn send_event(&self, ev: bs_protocol::ClientEvent) -> Result<(), String> {
            self.calls
                .lock()
                .unwrap()
                .push(format!("event {}", serde_json::to_string(&ev).unwrap()));
            if self.fail {
                Err("coupée".into())
            } else {
                Ok(())
            }
        }
        fn media_available(&self) -> bool {
            self.media
        }
        fn ack(&self, c: Snowflake, m: Snowflake) {
            self.calls.lock().unwrap().push(format!("ack {c} {m}"));
        }
    }

    #[tokio::test]
    async fn send_inserts_message_or_reports_failure() {
        let st = Stores::new();
        let ok: Arc<dyn Backend> = Arc::new(Fake::default());
        let m = execute(
            Effect::SendMessage {
                channel: sf(10),
                content: "a".into(),
            },
            st.clone(),
            ok,
        )
        .await;
        assert_eq!(m, Msg::Sent);
        assert!(st.messages.contains(sf(50)));
        let ko: Arc<dyn Backend> = Arc::new(Fake {
            fail: true,
            ..Default::default()
        });
        let m = execute(
            Effect::SendMessage {
                channel: sf(10),
                content: "b".into(),
            },
            st,
            ko,
        )
        .await;
        assert_eq!(
            m,
            Msg::SendFailed {
                content: "b".into(),
                error: "refusé".into()
            }
        );
    }

    #[tokio::test]
    async fn load_older_uses_oldest_id_as_cursor_and_prepends() {
        let st = Stores::new();
        st.messages.upsert(msg(100, 10));
        st.messages.upsert(msg(90, 10));
        let fake = Arc::new(Fake {
            page: vec![msg(70, 10), msg(80, 10)],
            ..Default::default()
        });
        let b: Arc<dyn Backend> = fake.clone();
        let m = execute(Effect::LoadOlder(sf(10)), st.clone(), b).await;
        assert_eq!(
            m,
            Msg::PageLoaded {
                channel: sf(10),
                count: 2
            }
        );
        assert_eq!(
            fake.calls.lock().unwrap()[0],
            format!("load 10 Some({:?})", sf(90))
        );
        let ids: Vec<_> = st
            .messages
            .list_by_channel(sf(10))
            .iter()
            .map(|m| m.id.as_u64())
            .collect();
        assert_eq!(ids, [70, 80, 90, 100]);
    }

    #[tokio::test]
    async fn load_latest_has_no_cursor_and_failure_is_reported() {
        let st = Stores::new();
        let fake = Arc::new(Fake::default());
        let b: Arc<dyn Backend> = fake.clone();
        execute(Effect::LoadLatest(sf(10)), st.clone(), b).await;
        assert_eq!(fake.calls.lock().unwrap()[0], "load 10 None");
        let ko: Arc<dyn Backend> = Arc::new(Fake {
            fail: true,
            ..Default::default()
        });
        assert_eq!(
            execute(Effect::LoadLatest(sf(10)), st, ko).await,
            Msg::Failed("réseau".into())
        );
    }

    #[test]
    fn update_acks_latest_message_synchronously() {
        let st = Stores::new();
        st.messages.upsert(msg(100, 10));
        st.messages.upsert(msg(120, 10));
        let fake = Arc::new(Fake::default());
        let mut app = App::signed_in(State::new(st, None), fake.clone());
        app.state.effects.push(Effect::MarkRead(sf(10)));
        let _ = update(&mut app, Msg::DismissError);
        assert_eq!(fake.calls.lock().unwrap().as_slice(), ["ack 10 120"]);
        assert!(app.state.effects.is_empty());
    }

    #[tokio::test]
    async fn load_around_replaces_channel_window() {
        let st = Stores::new();
        st.messages.upsert(msg(1, 10)); // ancien historique, non contigu
        let fake = Fake {
            page: vec![msg(50, 10), msg(51, 10)],
            ..Default::default()
        };
        let b: Arc<dyn Backend> = Arc::new(fake);
        let m = execute(
            Effect::LoadAround {
                channel: sf(10),
                message: sf(51),
            },
            st.clone(),
            b,
        )
        .await;
        assert_eq!(
            m,
            Msg::JumpLoaded {
                channel: sf(10),
                message: sf(51)
            }
        );
        let ids: Vec<_> = st
            .messages
            .list_by_channel(sf(10))
            .iter()
            .map(|x| x.id)
            .collect();
        assert_eq!(ids, [sf(50), sf(51)]);
    }
    #[tokio::test]
    async fn load_around_failure_keeps_store_and_reports() {
        let st = Stores::new();
        st.messages.upsert(msg(1, 10));
        let b: Arc<dyn Backend> = Arc::new(Fake {
            fail: true,
            ..Default::default()
        });
        let m = execute(
            Effect::LoadAround {
                channel: sf(10),
                message: sf(5),
            },
            st.clone(),
            b,
        )
        .await;
        assert_eq!(m, Msg::Failed("boom".into()));
        assert!(st.messages.contains(sf(1)));
    }
    #[test]
    fn highlight_position_is_relative_to_the_displayed_list() {
        let mut s = State::new(Stores::new(), None);
        s.selected_channel = Some(sf(10));
        for id in [1, 2, 3] {
            s.stores.messages.upsert(msg(id, 10));
        }
        s.highlight = Some(sf(2));
        assert_eq!(highlight_position(&s), Some(0.5));
        s.highlight = Some(sf(99));
        assert_eq!(highlight_position(&s), None);
    }

    // ---- DM ----

    #[tokio::test]
    async fn send_dm_inserts_the_message_and_bumps_the_conversation() {
        let st = Stores::new();
        st.dms.upsert(DmChannel {
            id: sf(30),
            name: None,
            is_group: false,
            members: vec![],
            last_activity: 1,
        });
        let b: Arc<dyn Backend> = Arc::new(Fake::default());
        let m = execute(
            Effect::SendDm {
                dm: sf(30),
                content: "a".into(),
            },
            st.clone(),
            b,
        )
        .await;
        assert_eq!(m, Msg::Sent);
        assert!(st.messages.contains(sf(51)));
        assert_eq!(st.dms.get(sf(30)).unwrap().last_activity, 900);
        let ko: Arc<dyn Backend> = Arc::new(Fake {
            fail: true,
            ..Default::default()
        });
        let m = execute(
            Effect::SendDm {
                dm: sf(30),
                content: "b".into(),
            },
            st,
            ko,
        )
        .await;
        assert_eq!(
            m,
            Msg::SendFailed {
                content: "b".into(),
                error: "refusé".into()
            }
        );
    }

    #[tokio::test]
    async fn dm_history_uses_the_dm_endpoints_and_the_oldest_id_as_cursor() {
        let st = Stores::new();
        st.messages.upsert(msg(100, 30));
        let fake = Arc::new(Fake {
            page: vec![msg(70, 30)],
            ..Default::default()
        });
        let b: Arc<dyn Backend> = fake.clone();
        let m = execute(Effect::LoadDmOlder(sf(30)), st.clone(), b.clone()).await;
        assert_eq!(
            m,
            Msg::PageLoaded {
                channel: sf(30),
                count: 1
            }
        );
        execute(Effect::LoadDmLatest(sf(30)), st.clone(), b).await;
        assert_eq!(
            fake.calls.lock().unwrap().as_slice(),
            [
                format!("dm-load 30 Some({:?})", sf(100)),
                "dm-load 30 None".to_string()
            ]
        );
        assert_eq!(st.messages.list_by_channel(sf(30)).len(), 2);
    }

    #[tokio::test]
    async fn open_dm_stores_the_conversation_or_reports_the_failure() {
        let st = Stores::new();
        let b: Arc<dyn Backend> = Arc::new(Fake::default());
        let m = execute(Effect::OpenDm(sf(8)), st.clone(), b).await;
        assert!(matches!(&m, Msg::DmOpened(d) if d.id == sf(70)));
        assert!(st.dms.contains(sf(70)));
        let ko: Arc<dyn Backend> = Arc::new(Fake {
            fail: true,
            ..Default::default()
        });
        assert_eq!(
            execute(Effect::OpenDm(sf(8)), st, ko).await,
            Msg::Failed("introuvable".into())
        );
    }

    // ---- Connexion ----

    struct FakeConnector {
        stores: Stores,
        closed: Arc<Mutex<u32>>,
    }
    impl Connector for FakeConnector {
        fn login(&self, c: Credentials) -> BoxFut<Result<Session, String>> {
            self.register(c)
        }
        fn register(&self, c: Credentials) -> BoxFut<Result<Session, String>> {
            let (stores, closed) = (self.stores.clone(), self.closed.clone());
            Box::pin(async move {
                if c.password.expose() != "ok" {
                    return Err("identifiants invalides".to_string());
                }
                let user: bs_protocol::User =
                    serde_json::from_str(r#"{"id":"7","username":"moi","status":"online"}"#)
                        .unwrap();
                Ok(Session {
                    auth: bs_core::Auth {
                        token: Secret::new("jeton-secret".into()),
                        user,
                        instance: bs_core::Origin::new("https://x.org").unwrap(),
                    },
                    stores,
                    backend: Arc::new(Fake::default()),
                    shutdown: Arc::new(move || *closed.lock().unwrap() += 1),
                })
            })
        }
    }

    fn seeded_stores() -> Stores {
        let st = Stores::new();
        st.spaces.upsert(bs_core::Space {
            id: sf(1),
            name: "s1".into(),
            owner_id: sf(9),
            created_at: 0,
        });
        st.channels.upsert(bs_core::Channel {
            id: sf(10),
            space_id: sf(1),
            name: "general".into(),
            kind: bs_core::ChannelKind::Text,
            position: 0,
            permissions: None,
            voice_access_only: false,
        });
        st
    }

    fn creds(pw: &str) -> Credentials {
        Credentials {
            instance: "x.org".into(),
            username: "moi".into(),
            password: Secret::new(pw.into()),
            invite: None,
        }
    }

    #[tokio::test]
    async fn connector_failure_becomes_an_auth_error_and_success_a_session_slot() {
        let c = FakeConnector {
            stores: seeded_stores(),
            closed: Default::default(),
        };
        assert_eq!(
            c.login(creds("non")).await.err().as_deref(),
            Some("identifiants invalides")
        );
        let s = c.login(creds("ok")).await.unwrap();
        let slot = SessionSlot::new(s);
        assert!(slot.take().is_some());
        assert!(
            slot.take().is_none(),
            "une session ne s'installe qu'une fois"
        );
        assert!(!format!("{slot:?}").contains("jeton"));
    }

    #[tokio::test]
    async fn logged_in_installs_the_session_opens_the_first_channel_and_logout_closes_it() {
        let closed = Arc::new(Mutex::new(0));
        let c = Arc::new(FakeConnector {
            stores: seeded_stores(),
            closed: closed.clone(),
        });
        let mut app = App::signed_out(c.clone(), "x.org");
        assert!(app.backend.is_none());
        let session = c.login(creds("ok")).await.unwrap();
        let _ = update(&mut app, Msg::LoggedIn(SessionSlot::new(session)));
        assert_eq!(app.state.screen, Screen::Chat);
        assert_eq!(app.state.selected_channel, Some(sf(10)));
        assert!(app.backend.is_some());
        assert_eq!(app.state.me.as_ref().unwrap().user.username, "moi");
        assert!(
            app.state.effects.is_empty(),
            "les effets sont consommés par update"
        );

        let _ = update(&mut app, Msg::Logout);
        assert_eq!(*closed.lock().unwrap(), 1, "connexion WS fermée");
        assert!(app.backend.is_none());
        assert_eq!(app.state.screen, Screen::SignedOut);
        assert_eq!(app.state.auth.instance, "x.org");
        drop(app);
        assert_eq!(*closed.lock().unwrap(), 1, "pas de double fermeture");
    }

    #[test]
    fn replacing_a_session_closes_the_previous_connection() {
        let closed = Arc::new(Mutex::new(0));
        let c = FakeConnector {
            stores: seeded_stores(),
            closed: closed.clone(),
        };
        let rt = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let mut app = App::signed_out(
            Arc::new(FakeConnector {
                stores: seeded_stores(),
                closed: closed.clone(),
            }),
            "x",
        );
        for _ in 0..2 {
            let s = rt.block_on(c.login(creds("ok"))).unwrap();
            let _ = update(&mut app, Msg::LoggedIn(SessionSlot::new(s)));
        }
        assert_eq!(*closed.lock().unwrap(), 1);
        drop(app);
        assert_eq!(*closed.lock().unwrap(), 2);
    }

    #[test]
    fn authentication_without_a_connector_fails_cleanly() {
        let st = State::signed_out("x.org");
        let mut app = App::signed_in(st, Arc::new(Fake::default()));
        app.backend = None;
        app.state
            .update(Msg::AuthInput(AuthField::Username, "a".into()));
        app.state
            .update(Msg::AuthInput(AuthField::Password, "b".into()));
        let _ = update(&mut app, Msg::AuthSubmit);
        assert!(!app.state.auth.busy);
        assert!(app.state.error.is_some());
    }

    // ---- Vues (construction de l'arbre de widgets, sans rendu) ----

    #[test]
    fn every_screen_builds() {
        let mut s = State::signed_out("x.org");
        let _ = view(&s);
        s.update(Msg::AuthToggleMode);
        s.error = Some("oups".into());
        let _ = view(&s);
        s.auth.busy = true;
        let _ = view(&s);

        let mut s = State::new(seeded_stores(), None);
        s.stores.dms.upsert(DmChannel {
            id: sf(30),
            name: Some("Équipe".into()),
            is_group: true,
            members: vec![DmMember {
                id: sf(8),
                username: "alice".into(),
                display_name: None,
            }],
            last_activity: 0,
        });
        s.stores.messages.upsert(msg(100, 10));
        s.stores.messages.upsert(msg(101, 30));
        s.open_first();
        let _ = view(&s); // canal avec historique non épuisé
        s.update(Msg::SelectDm(sf(30)));
        let _ = view(&s);
        s.update(Msg::ShowDms);
        s.selected_dm = None;
        let _ = view(&s); // aucune conversation choisie
    }

    fn space_wire(id: &str) -> bs_protocol::SpaceWire {
        serde_json::from_value(serde_json::json!({
            "id": id, "name": "rejoint", "ownerId": "9",
            "channels": [{"id":"50","spaceId": id,"name":"general","type":"text","position":0}]
        }))
        .unwrap()
    }

    // ---- Invitations, découverte, groupes ----

    #[tokio::test]
    async fn join_by_code_inserts_the_space_with_its_channels() {
        let st = Stores::new();
        let fake = Arc::new(Fake::default());
        let b: Arc<dyn Backend> = fake.clone();
        let m = execute(Effect::JoinByCode("abc".into()), st.clone(), b).await;
        assert_eq!(m, Msg::SpaceJoined(sf(5)));
        assert!(st.spaces.contains(sf(5)) && st.channels.get(sf(50)).is_some());
        assert_eq!(fake.calls.lock().unwrap().as_slice(), ["join abc"]);
        let ko: Arc<dyn Backend> = Arc::new(Fake {
            fail: true,
            ..Default::default()
        });
        assert_eq!(
            execute(Effect::JoinByCode("x".into()), st, ko).await,
            Msg::Failed("code invalide".into())
        );
    }

    #[tokio::test]
    async fn public_join_invite_explore_and_group_effects_report_results() {
        let st = Stores::new();
        let b: Arc<dyn Backend> = Arc::new(Fake::default());
        assert_eq!(
            execute(Effect::JoinPublic(sf(7)), st.clone(), b.clone()).await,
            Msg::SpaceJoined(sf(7))
        );
        assert!(st.spaces.contains(sf(7)));
        assert_eq!(
            execute(Effect::CreateInvite(sf(7)), st.clone(), b.clone()).await,
            Msg::InviteCreated("abc123".into())
        );
        assert!(
            matches!(execute(Effect::Explore("p".into()), st.clone(), b.clone()).await, Msg::ExploreLoaded(v) if v.len() == 1)
        );
        let m = execute(Effect::CreateGroup(vec![sf(2), sf(3)]), st.clone(), b).await;
        assert!(matches!(&m, Msg::DmOpened(d) if d.is_group && d.id == sf(80)));
        assert!(st.dms.contains(sf(80)));
        let ko: Arc<dyn Backend> = Arc::new(Fake {
            fail: true,
            ..Default::default()
        });
        assert_eq!(
            execute(Effect::CreateGroup(vec![sf(2), sf(3)]), st, ko).await,
            Msg::Failed("amitié requise".into())
        );
    }

    #[test]
    fn invitation_panels_and_banners_build() {
        let mut s = State::new(voice_stores(), None);
        s.update(Msg::SelectSpace(sf(1)));
        s.notice = Some("Code d'invitation : abc".into());
        s.toasts = vec![
            crate::state::Toast {
                conversation: sf(30),
                is_dm: true,
                message: sf(1),
                text: "alice : salut".into(),
            },
            crate::state::Toast {
                conversation: sf(10),
                is_dm: false,
                message: sf(2),
                text: "bob : yo".into(),
            },
        ];
        let _ = view(&s);
        s.update(Msg::ShowExplore);
        s.update(Msg::ExploreLoaded(vec![
            bs_core::ExploreEntry {
                id: sf(5),
                name: "a".into(),
                members: 1,
                visibility: "public".into(),
                joined: false,
            },
            bs_core::ExploreEntry {
                id: sf(6),
                name: "b".into(),
                members: 2,
                visibility: "request".into(),
                joined: false,
            },
            bs_core::ExploreEntry {
                id: sf(1),
                name: "c".into(),
                members: 2,
                visibility: "public".into(),
                joined: true,
            },
        ]));
        let _ = view(&s);
        s.update(Msg::ShowDms);
        s.update(Msg::GroupStart);
        let _ = view(&s);
    }

    // ---- Présence et voix ----

    fn voice_stores() -> Stores {
        let st = seeded_stores();
        st.channels.upsert(bs_core::Channel {
            id: sf(11),
            space_id: sf(1),
            name: "vocal".into(),
            kind: bs_core::ChannelKind::Voice,
            position: 1,
            permissions: None,
            voice_access_only: false,
        });
        st
    }

    #[tokio::test]
    async fn set_status_updates_the_presence_store_only_on_success() {
        let st = Stores::new();
        let ok = Arc::new(Fake::default());
        let b: Arc<dyn Backend> = ok.clone();
        let m = execute(
            Effect::SetStatus {
                me: sf(7),
                status: ChosenStatus::Dnd,
            },
            st.clone(),
            b,
        )
        .await;
        assert_eq!(m, Msg::Done);
        assert_eq!(st.presence.status(sf(7)), bs_protocol::UserStatus::Dnd);
        assert_eq!(ok.calls.lock().unwrap().as_slice(), ["status Dnd"]);
        let ko: Arc<dyn Backend> = Arc::new(Fake {
            fail: true,
            ..Default::default()
        });
        let m = execute(
            Effect::SetStatus {
                me: sf(7),
                status: ChosenStatus::Idle,
            },
            st.clone(),
            ko,
        )
        .await;
        assert_eq!(m, Msg::Failed("refusé".into()));
        assert_eq!(
            st.presence.status(sf(7)),
            bs_protocol::UserStatus::Dnd,
            "inchangé"
        );
    }

    #[tokio::test]
    async fn voice_effects_send_the_signaling_events() {
        let st = voice_stores();
        let fake = Arc::new(Fake::default());
        let b: Arc<dyn Backend> = fake.clone();
        assert_eq!(
            execute(Effect::JoinVoice(sf(11)), st.clone(), b.clone()).await,
            Msg::Done
        );
        assert_eq!(
            execute(Effect::LeaveVoice, st.clone(), b.clone()).await,
            Msg::Done
        );
        let flags = bs_protocol::VoiceFlags {
            is_muted: true,
            is_deafened: true,
            ..Default::default()
        };
        execute(Effect::VoiceStatus(flags), st.clone(), b).await;
        {
            let calls = fake.calls.lock().unwrap();
            assert_eq!(calls[0], r#"event {"type":"voice_join","channelId":"11"}"#);
            assert_eq!(calls[1], r#"event {"type":"voice_leave"}"#);
            assert!(
                calls[2].contains(r#""isMuted":true"#) && calls[2].contains(r#""isDeafened":true"#)
            );
        }
        // Salon texte : refusé avant tout envoi.
        let b: Arc<dyn Backend> = fake.clone();
        assert!(matches!(
            execute(Effect::JoinVoice(sf(10)), st.clone(), b).await,
            Msg::Failed(_)
        ));
        assert_eq!(fake.calls.lock().unwrap().len(), 3);
        // Connexion coupée : l'échec est rapporté.
        let ko: Arc<dyn Backend> = Arc::new(Fake {
            fail: true,
            ..Default::default()
        });
        assert_eq!(
            execute(Effect::LeaveVoice, st, ko).await,
            Msg::Failed("coupée".into())
        );
    }

    #[test]
    fn media_capability_is_read_from_the_backend_at_install() {
        for media in [false, true] {
            let mut app =
                App::signed_in(State::new(voice_stores(), None), Arc::new(Fake::default()));
            let fake = Fake {
                media,
                ..Default::default()
            };
            app.state.media_available = false;
            let session = Session {
                auth: bs_core::Auth {
                    token: Secret::new("t".into()),
                    user: serde_json::from_str(r#"{"id":"7","username":"moi","status":"online"}"#)
                        .unwrap(),
                    instance: bs_core::Origin::new("https://x.org").unwrap(),
                },
                stores: voice_stores(),
                backend: Arc::new(fake),
                shutdown: Arc::new(|| {}),
            };
            let _ = update(&mut app, Msg::LoggedIn(SessionSlot::new(session)));
            assert_eq!(app.state.media_available, media);
            assert_eq!(
                app.state.selected_channel,
                Some(sf(10)),
                "le salon vocal n'est pas ouvert comme texte"
            );
        }
    }

    #[test]
    fn sidebar_with_voice_participants_and_presence_builds() {
        let mut s = State::new(voice_stores(), None);
        s.me = Some(bs_core::Auth {
            token: Secret::new("t".into()),
            user: serde_json::from_str(r#"{"id":"7","username":"moi","status":"online"}"#).unwrap(),
            instance: bs_core::Origin::new("https://x.org").unwrap(),
        });
        s.stores.voice.join(sf(7), sf(11));
        s.stores.voice.join(sf(8), sf(11));
        s.stores.presence.set(sf(7), bs_protocol::UserStatus::Idle);
        s.open_first();
        let _ = view(&s);
        s.update(Msg::ShowDms);
        let _ = view(&s);
    }
}
