//! Vue Iced : sidebar (espaces + canaux), liste de messages, composer.
use crate::{
    state::{Effect, Load, Msg, State},
    time::format_ms,
};
use bs_core::{Backend, Stores};
use bs_protocol::Snowflake;
use iced::{
    widget::{button, column, container, row, scrollable, text, text_input, Column},
    Element, Length, Task,
};
use std::{sync::Arc, time::Duration};

/// Fréquence de rafraîchissement (les stores sont alimentés hors UI par le WS).
const TICK: Duration = Duration::from_millis(250);

/// État Iced : état pur + port réseau.
pub struct App {
    pub state: State,
    pub backend: Arc<dyn Backend>,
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
    app.state.update(msg);
    let mut tasks = Vec::new();
    if std::mem::take(&mut app.state.scroll_to_highlight) {
        if let Some(y) = highlight_position(&app.state) {
            tasks.push(iced::widget::operation::snap_to(
                messages_id(),
                iced::widget::operation::RelativeOffset {
                    x: None,
                    y: Some(y),
                },
            ));
        }
    }
    for effect in std::mem::take(&mut app.state.effects) {
        match effect {
            Effect::MarkRead(c) => {
                if let Some(m) = app.state.stores.messages.latest_id(c) {
                    app.backend.ack(c, m);
                }
            }
            e => tasks.push(Task::perform(
                execute(e, app.state.stores.clone(), app.backend.clone()),
                |m| m,
            )),
        }
    }
    Task::batch(tasks)
}

/// Exécute une action réseau et met à jour les stores ; renvoie le message de résultat.
/// (`MarkRead` est traité de façon synchrone dans `update`.)
pub async fn execute(effect: Effect, stores: Stores, backend: Arc<dyn Backend>) -> Msg {
    async fn page(
        channel: Snowflake,
        before: Option<Snowflake>,
        stores: &Stores,
        backend: &Arc<dyn Backend>,
    ) -> Msg {
        match backend.load_messages(channel, before).await {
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
        Effect::LoadLatest(c) => page(c, None, &stores, &backend).await,
        Effect::LoadOlder(c) => {
            let before = stores.messages.oldest_id(c);
            page(c, before, &stores, &backend).await
        }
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
    let mut sidebar = Column::new().spacing(4).padding(8).width(220);
    sidebar = sidebar.push(text("Espaces").size(14));
    for sp in state.stores.spaces.list() {
        let mark = if state.selected_space == Some(sp.id) {
            "▸ "
        } else {
            ""
        };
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
    if let Some(space) = state.selected_space {
        sidebar = sidebar.push(text("Canaux").size(14));
        for ch in state.stores.channels.list_by_space(space) {
            let mark = if state.selected_channel == Some(ch.id) {
                "▸ "
            } else {
                ""
            };
            let unread = match state.stores.unread.count(ch.id) {
                0 => String::new(),
                n if n >= 100 => " (99+)".into(), // plafond serveur
                n => format!(" ({n})"),
            };
            sidebar = sidebar.push(
                button(text(format!("{mark}# {}{unread}", ch.name)))
                    .width(Length::Fill)
                    .on_press(Msg::SelectChannel(ch.id)),
            );
        }
    }
    let sidebar = scrollable(sidebar).height(Length::Fill);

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
    main = main.push(messages(state));
    let composer: Element<'_, Msg> = if state.selected_channel.is_some() && !state.can_send() {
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
    row![sidebar, container(main).width(Length::Fill)].into()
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
    let Some(channel) = state.selected_channel else {
        return text("Sélectionnez un canal").into();
    };
    if state.load == Load::Loading {
        return text("Chargement…").into();
    }
    let older = (state.load == Load::LoadingOlder)
        .then(|| text("Chargement des messages plus anciens…").size(12));
    let list = state.stores.messages.list_by_channel(channel);
    if list.is_empty() {
        return text("Aucun message").into();
    }
    let mut col = Column::new().spacing(6).width(Length::Fill);
    if let Some(t) = older {
        col = col.push(t);
    }
    for m in list {
        let author = if m.is_system {
            "Système".to_string()
        } else {
            state.author_label(m.user_id)
        };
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
        col = col.push(column![
            text(format!(
                "{mark}{} — {}{edited}",
                author,
                format_ms(m.created_at)
            ))
            .size(12),
            text(m.content.unwrap_or_default()),
        ]);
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
    use bs_core::{BoxFut, Message};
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
        let mut app = App {
            state: State::new(st, None),
            backend: fake.clone(),
        };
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
}
