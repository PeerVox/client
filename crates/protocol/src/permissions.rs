//! Bits de permission. Source unique : `packages/shared/src/permissions.ts:5-30`
//! (`PermissionBits`). Sur le fil : chaîne décimale (`myPermissions`).

/// Valeurs des bits (`1n << n` côté upstream).
pub mod bit {
    pub const ADMINISTRATOR: u64 = 1 << 0;
    pub const VIEW_CHANNEL: u64 = 1 << 1;
    pub const MANAGE_CHANNELS: u64 = 1 << 2;
    pub const MANAGE_ROLES: u64 = 1 << 3;
    pub const MANAGE_SPACE: u64 = 1 << 4;
    pub const CREATE_INVITE: u64 = 1 << 5;
    pub const KICK_MEMBERS: u64 = 1 << 6;
    pub const BAN_MEMBERS: u64 = 1 << 7;
    pub const SEND_MESSAGES: u64 = 1 << 10;
    pub const MANAGE_MESSAGES: u64 = 1 << 11;
    pub const ATTACH_FILES: u64 = 1 << 12;
    pub const READ_MESSAGE_HISTORY: u64 = 1 << 13;
    pub const ADD_REACTIONS: u64 = 1 << 14;
    pub const MENTION_EVERYONE: u64 = 1 << 15;
    pub const CONNECT: u64 = 1 << 20;
    pub const SPEAK: u64 = 1 << 21;
    pub const MUTE_MEMBERS: u64 = 1 << 22;
    pub const DEAFEN_MEMBERS: u64 = 1 << 23;
    pub const MOVE_MEMBERS: u64 = 1 << 24;
    pub const STREAM: u64 = 1 << 25;
    pub const DISCONNECT_MEMBERS: u64 = 1 << 26;
}

/// Masque de permissions. `ADMINISTRATOR` accorde tout (`hasPermissionBit`, permissions.ts:49-55).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PermissionBits(pub u64);

impl PermissionBits {
    /// Chaîne décimale canonique (`parsePermissionString`, permissions.ts:74) : pas de signe,
    /// d'espace ni de zéro initial. `None` sinon (ou si > 64 bits).
    pub fn parse(s: &str) -> Option<Self> {
        let canonical = s == "0" || (!s.starts_with('0') && !s.is_empty());
        if !canonical || !s.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        s.parse().ok().map(Self)
    }

    pub fn bits(self) -> u64 {
        self.0
    }

    /// Tous les bits de `required` sont accordés (ou `ADMINISTRATOR`).
    pub fn has(self, required: u64) -> bool {
        self.0 & bit::ADMINISTRATOR != 0 || self.0 & required == required
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bit_values_match_upstream() {
        assert_eq!(bit::VIEW_CHANNEL, 2);
        assert_eq!(bit::SEND_MESSAGES, 1024);
        assert_eq!(bit::MANAGE_MESSAGES, 2048);
        assert_eq!(bit::READ_MESSAGE_HISTORY, 8192);
        assert_eq!(bit::DISCONNECT_MEMBERS, 1 << 26);
    }

    #[test]
    fn parse_accepts_only_canonical_decimal() {
        assert_eq!(PermissionBits::parse("1024"), Some(PermissionBits(1024)));
        assert_eq!(PermissionBits::parse("0"), Some(PermissionBits(0)));
        for bad in [
            "",
            "01",
            "-1",
            " 1",
            "1 ",
            "0x10",
            "1.0",
            "abc",
            "99999999999999999999",
        ] {
            assert_eq!(PermissionBits::parse(bad), None, "{bad:?}");
        }
    }

    #[test]
    fn has_requires_all_bits_and_admin_grants_all() {
        let p = PermissionBits(bit::VIEW_CHANNEL | bit::SEND_MESSAGES);
        assert!(p.has(bit::SEND_MESSAGES));
        assert!(p.has(bit::VIEW_CHANNEL | bit::SEND_MESSAGES));
        assert!(!p.has(bit::MANAGE_MESSAGES));
        assert!(!p.has(bit::SEND_MESSAGES | bit::MANAGE_MESSAGES));
        assert!(PermissionBits(bit::ADMINISTRATOR).has(bit::MANAGE_MESSAGES));
        assert!(!PermissionBits(0).has(bit::VIEW_CHANNEL));
    }
}
