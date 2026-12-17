//! État de l'UI (modèle Elm) : pur, sans rendu, testable.
use bs_core::{Auth, ChannelStore, MessageStore, SpaceStore};
use bs_protocol::Snowflake;

/// État de chargement de la zone messages.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Load {
    Idle,
    Loading,
}

/// Événements de l'UI.
#[derive(Clone, Debug, PartialEq)]
pub enum Msg {
    SelectSpace(Snowflake),
    SelectChannel(Snowflake),
    DraftChanged(String),
    Send,
    /// Défilement de la liste ; `at_top` = haut atteint (pagination arrière, M1.4).
    Scrolled {
        at_top: bool,
    },
    /// Les stores ont été remplis : fin du chargement.
    Loaded,
    Failed(String),
    DismissError,
}

/// Actions réseau demandées par l'UI ; exécutées par M1.4 qui vide `State::effects`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Effect {
    /// `POST /channels/:id/messages`
    SendMessage { channel: Snowflake, content: String },
    /// `PUT /channels/:id/read`
    MarkRead(Snowflake),
    /// Page de messages plus anciens.
    LoadOlder(Snowflake),
}

pub struct State {
    pub spaces: SpaceStore,
    pub channels: ChannelStore,
    pub messages: MessageStore,
    pub me: Option<Auth>,
    pub selected_space: Option<Snowflake>,
    pub selected_channel: Option<Snowflake>,
    pub draft: String,
    pub load: Load,
    pub error: Option<String>,
    pub effects: Vec<Effect>,
}

impl State {
    pub fn new(
        spaces: SpaceStore,
        channels: ChannelStore,
        messages: MessageStore,
        me: Option<Auth>,
    ) -> Self {
        Self {
            spaces,
            channels,
            messages,
            me,
            selected_space: None,
            selected_channel: None,
            draft: String::new(),
            load: Load::Idle,
            error: None,
            effects: Vec::new(),
        }
    }

    pub fn update(&mut self, msg: Msg) {
        match msg {
            Msg::SelectSpace(id) => {
                if self.spaces.contains(id) && self.selected_space != Some(id) {
                    self.selected_space = Some(id);
                    self.selected_channel = None;
                    self.draft.clear();
                }
            }
            Msg::SelectChannel(id) => {
                // Le canal doit exister et appartenir à l'espace sélectionné.
                let ok = self
                    .channels
                    .get(id)
                    .is_some_and(|c| Some(c.space_id) == self.selected_space);
                if ok && self.selected_channel != Some(id) {
                    self.selected_channel = Some(id);
                    self.load = Load::Loading;
                    self.effects.push(Effect::MarkRead(id));
                }
            }
            Msg::DraftChanged(s) => self.draft = s,
            Msg::Send => {
                let content = self.draft.trim();
                if let (Some(channel), false) = (self.selected_channel, content.is_empty()) {
                    self.effects.push(Effect::SendMessage {
                        channel,
                        content: content.to_owned(),
                    });
                    self.draft.clear();
                }
            }
            Msg::Scrolled { at_top } => {
                if let (true, Some(c), Load::Idle) = (at_top, self.selected_channel, &self.load) {
                    self.effects.push(Effect::LoadOlder(c));
                }
            }
            Msg::Loaded => {
                self.load = Load::Idle;
                self.error = None;
            }
            Msg::Failed(e) => {
                self.load = Load::Idle;
                self.error = Some(e);
            }
            Msg::DismissError => self.error = None,
        }
    }

    /// Nom affiché pour l'auteur : le serveur n'envoie que `userId` dans
    /// `Message` ; seul l'utilisateur connecté est résolu en M1.3.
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

    fn state() -> State {
        let (sp, ch, ms) = (SpaceStore::new(), ChannelStore::new(), MessageStore::new());
        for id in [1, 2] {
            sp.upsert(Space {
                id: sf(id),
                name: format!("s{id}"),
                owner_id: sf(9),
                created_at: 0,
            });
        }
        ch.upsert(Channel {
            id: sf(10),
            space_id: sf(1),
            name: "a".into(),
            kind: ChannelKind::Text,
            position: 0,
            permissions: 0,
        });
        ch.upsert(Channel {
            id: sf(20),
            space_id: sf(2),
            name: "b".into(),
            kind: ChannelKind::Text,
            position: 0,
            permissions: 0,
        });
        ms.upsert(Message {
            id: sf(100),
            channel_id: sf(10),
            user_id: sf(7),
            content: Some("hi".into()),
            created_at: 0,
            edited_at: None,
        });
        let user: User =
            serde_json::from_str(r#"{"id":"7","username":"moi","status":"online"}"#).unwrap();
        let me = Auth {
            token: Secret::new("t".into()),
            user,
            instance: Origin::new("https://x.org").unwrap(),
        };
        State::new(sp, ch, ms, Some(me))
    }

    #[test]
    fn select_space_then_channel_queues_mark_read() {
        let mut s = state();
        s.update(Msg::SelectChannel(sf(10))); // espace non choisi : ignoré
        assert_eq!(s.selected_channel, None);
        s.update(Msg::SelectSpace(sf(1)));
        s.update(Msg::SelectChannel(sf(10)));
        assert_eq!(s.selected_channel, Some(sf(10)));
        assert_eq!(s.load, Load::Loading);
        assert_eq!(s.effects, [Effect::MarkRead(sf(10))]);
        s.update(Msg::Loaded);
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
        s.update(Msg::SelectSpace(sf(1)));
        s.update(Msg::SelectChannel(sf(10)));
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
        s.update(Msg::SelectSpace(sf(1)));
        s.update(Msg::SelectChannel(sf(10)));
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
    fn scrolled_to_top_only_when_idle() {
        let mut s = state();
        s.update(Msg::Scrolled { at_top: true });
        assert!(s.effects.is_empty());
        s.update(Msg::SelectSpace(sf(1)));
        s.update(Msg::SelectChannel(sf(10)));
        s.effects.clear();
        s.update(Msg::Scrolled { at_top: true }); // encore Loading
        assert!(s.effects.is_empty());
        s.update(Msg::Loaded);
        s.update(Msg::Scrolled { at_top: false }); // milieu de liste : rien
        assert!(s.effects.is_empty());
        s.update(Msg::Scrolled { at_top: true });
        assert_eq!(s.effects, [Effect::LoadOlder(sf(10))]);
    }

    #[test]
    fn error_set_and_dismissed() {
        let mut s = state();
        s.update(Msg::SelectSpace(sf(1)));
        s.update(Msg::SelectChannel(sf(10)));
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
}
