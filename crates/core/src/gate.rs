//! Gating des actions selon les permissions du viewer sur un canal.
//!
//! Le client ne recalcule PAS les permissions (rôles, overrides, hiérarchie) :
//! le serveur les calcule et envoie `myPermissions` par canal ; le client lit
//! « au même périmètre que la route serveur » (`docs/systems/permissions.md`,
//! « Client gating »). Le gating UI n'est qu'un confort : le serveur reste
//! l'autorité (`403 missing_permission`). Permissions inconnues (`None`) ⇒ on
//! n'empêche rien et on laisse le serveur trancher.
use crate::{Channel, Message};
use bs_protocol::{permissions::bit, PermissionBits, Snowflake};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChannelGate(Option<PermissionBits>);

/// Permissions du viewer sur ce canal (`None` si le serveur ne les a pas fournies).
pub fn channel_permissions(ch: &Channel) -> Option<PermissionBits> {
    ch.permissions.map(PermissionBits)
}

impl ChannelGate {
    pub fn for_channel(ch: &Channel) -> Self {
        Self(channel_permissions(ch))
    }

    fn allows(&self, required: u64) -> bool {
        self.0.is_none_or(|p| p.has(required))
    }

    /// `VIEW_CHANNEL`.
    pub fn can_view(&self) -> bool {
        self.allows(bit::VIEW_CHANNEL)
    }

    /// `SEND_MESSAGES` (`routes/messages.ts:337`).
    pub fn can_send(&self) -> bool {
        self.allows(bit::SEND_MESSAGES)
    }

    /// `VIEW_CHANNEL | READ_MESSAGE_HISTORY` (`routes/messages.ts:292`).
    pub fn can_read_history(&self) -> bool {
        self.allows(bit::VIEW_CHANNEL | bit::READ_MESSAGE_HISTORY)
    }

    /// Édition : auteur seul, jamais un message système (`system_message_immutable`) ;
    /// `MANAGE_MESSAGES` n'autorise pas à éditer les messages d'autrui (protocol-ws.md, `message_edit`).
    pub fn can_edit(&self, msg: &Message, me: Snowflake) -> bool {
        msg.user_id == me && !msg.is_system
    }

    /// Suppression : auteur, ou `MANAGE_MESSAGES` sur ce canal (`routes/messages.ts:556-559`).
    pub fn can_delete(&self, msg: &Message, me: Snowflake) -> bool {
        msg.user_id == me || self.allows(bit::MANAGE_MESSAGES)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ChannelKind;

    fn sf(n: u64) -> Snowflake {
        Snowflake::parse(&n.to_string()).unwrap()
    }
    fn chan(perms: Option<u64>) -> Channel {
        Channel {
            id: sf(1),
            space_id: sf(2),
            name: "c".into(),
            kind: ChannelKind::Text,
            position: 0,
            permissions: perms,
            voice_access_only: false,
        }
    }
    fn msg(author: u64, system: bool) -> Message {
        Message {
            id: sf(5),
            channel_id: sf(1),
            user_id: sf(author),
            content: None,
            created_at: 0,
            edited_at: None,
            is_system: system,
            embeds: vec![],
        }
    }
    fn gate(p: Option<u64>) -> ChannelGate {
        ChannelGate::for_channel(&chan(p))
    }

    #[test]
    fn default_member_can_send_but_not_moderate() {
        let g = gate(Some(
            bit::VIEW_CHANNEL | bit::SEND_MESSAGES | bit::READ_MESSAGE_HISTORY,
        ));
        assert!(g.can_view() && g.can_send() && g.can_read_history());
        assert!(!g.can_delete(&msg(9, false), sf(7)));
    }

    #[test]
    fn override_denying_send_hides_composer() {
        let g = gate(Some(bit::VIEW_CHANNEL | bit::READ_MESSAGE_HISTORY));
        assert!(!g.can_send() && g.can_view());
    }

    #[test]
    fn history_needs_both_bits() {
        assert!(!gate(Some(bit::VIEW_CHANNEL)).can_read_history());
        assert!(!gate(Some(bit::READ_MESSAGE_HISTORY)).can_read_history());
    }

    #[test]
    fn delete_own_or_with_manage_messages() {
        let none = gate(Some(bit::VIEW_CHANNEL | bit::SEND_MESSAGES));
        assert!(none.can_delete(&msg(7, false), sf(7)));
        assert!(!none.can_delete(&msg(8, false), sf(7)));
        let moderator = gate(Some(bit::MANAGE_MESSAGES));
        assert!(moderator.can_delete(&msg(8, false), sf(7)));
    }

    #[test]
    fn edit_is_author_only_and_never_system_even_for_admin() {
        let admin = gate(Some(bit::ADMINISTRATOR));
        assert!(admin.can_edit(&msg(7, false), sf(7)));
        assert!(!admin.can_edit(&msg(8, false), sf(7)));
        assert!(!admin.can_edit(&msg(7, true), sf(7)));
        assert!(admin.can_send() && admin.can_delete(&msg(8, false), sf(7)));
    }

    #[test]
    fn unknown_permissions_do_not_block() {
        let g = gate(None);
        assert!(g.can_send() && g.can_view() && g.can_read_history());
        assert_eq!(channel_permissions(&chan(None)), None);
    }

    #[test]
    fn zero_permissions_block_everything() {
        let g = gate(Some(0));
        assert!(!g.can_send() && !g.can_view());
        assert!(!g.can_delete(&msg(8, false), sf(7)));
    }
}
