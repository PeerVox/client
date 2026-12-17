//! Vue Iced : sidebar (espaces + canaux), liste de messages, composer.
use crate::{
    state::{Load, Msg, State},
    time::format_ms,
};
use iced::{
    widget::{button, column, container, row, scrollable, text, text_input, Column},
    Element, Length,
};

/// Lance la fenêtre. Bloque jusqu'à sa fermeture.
pub fn run(state: State) -> iced::Result {
    // `Option` : `boot` est un `Fn` mais ne s'exécute qu'une fois.
    let cell = std::sync::Mutex::new(Some(state));
    iced::application(
        move || cell.lock().unwrap().take().expect("boot appelé une fois"),
        State::update,
        view,
    )
    .title("Backspace")
    .run()
}

pub fn view(state: &State) -> Element<'_, Msg> {
    let mut sidebar = Column::new().spacing(4).padding(8).width(220);
    sidebar = sidebar.push(text("Espaces").size(14));
    for sp in state.spaces.list() {
        let mark = if state.selected_space == Some(sp.id) {
            "▸ "
        } else {
            ""
        };
        sidebar = sidebar.push(
            button(text(format!("{mark}{}", sp.name)))
                .width(Length::Fill)
                .on_press(Msg::SelectSpace(sp.id)),
        );
    }
    if let Some(space) = state.selected_space {
        sidebar = sidebar.push(text("Canaux").size(14));
        for ch in state.channels.list_by_space(space) {
            let mark = if state.selected_channel == Some(ch.id) {
                "▸ "
            } else {
                ""
            };
            sidebar = sidebar.push(
                button(text(format!("{mark}# {}", ch.name)))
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
    main = main.push(
        row![
            text_input("Écrire un message…", &state.draft)
                .on_input(Msg::DraftChanged)
                .on_submit(Msg::Send)
                .width(Length::Fill),
            button("Envoyer").on_press_maybe(
                (state.selected_channel.is_some() && !state.draft.trim().is_empty())
                    .then_some(Msg::Send)
            ),
        ]
        .spacing(8),
    );
    row![sidebar, container(main).width(Length::Fill)].into()
}

fn messages(state: &State) -> Element<'_, Msg> {
    let Some(channel) = state.selected_channel else {
        return text("Sélectionnez un canal").into();
    };
    if state.load == Load::Loading {
        return text("Chargement…").into();
    }
    let list = state.messages.list_by_channel(channel);
    if list.is_empty() {
        return text("Aucun message").into();
    }
    let mut col = Column::new().spacing(6).width(Length::Fill);
    for m in list {
        let edited = if m.edited_at.is_some() {
            " (modifié)"
        } else {
            ""
        };
        col = col.push(column![
            text(format!(
                "{} — {}{edited}",
                state.author_label(m.user_id),
                format_ms(m.created_at)
            ))
            .size(12),
            text(m.content.unwrap_or_default()),
        ]);
    }
    scrollable(col)
        .height(Length::Fill)
        .on_scroll(|v| Msg::Scrolled {
            at_top: v.absolute_offset().y <= 0.0,
        })
        .into()
}
