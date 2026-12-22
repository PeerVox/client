//! Bits de permission. Source unique : `packages/shared/src/permissions.ts:5-30`
//! (`PermissionBits`). Sur le fil : chaîne décimale (`myPermissions`).
use std::collections::HashMap;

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

/// Version d'un override inexistant (`NO_OVERRIDE_VERSION`, permissions.ts).
pub const NO_OVERRIDE_VERSION: &str = "none";

/// Forme canonique d'une valeur de permissions stockée (`canonicalPermissionString`) :
/// décimal canonique, sinon `0`. Les anciennes lignes au format tableau JSON ne sont pas lues.
pub fn canonical_permission_string(stored: Option<&str>) -> String {
    stored
        .and_then(PermissionBits::parse)
        .map_or_else(|| "0".into(), |p| p.bits().to_string())
}

/// FNV-1a 64 bits d'une chaîne ASCII, en 16 chiffres hexadécimaux minuscules (`fnv1a64`).
fn fnv1a64(text: &str) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in text.bytes() {
        hash ^= u64::from(b);
        hash = hash.wrapping_mul(0x0000_0100_0000_01b3);
    }
    format!("{hash:016x}")
}

/// Version des permissions d'un rôle, à renvoyer en `permissionsVersion` d'un `PATCH`
/// (`rolePermissionsVersion`). Elle dérive de la valeur : pas de colonne stockée.
pub fn role_permissions_version(permissions: Option<&str>) -> String {
    fnv1a64(&format!(
        "role:{}",
        canonical_permission_string(permissions)
    ))
}

/// Version d'un override (`overrideVersion`) ; `None` = la cible n'a pas de ligne.
pub fn override_version(row: Option<(&str, &str)>) -> String {
    match row {
        None => NO_OVERRIDE_VERSION.into(),
        Some((allow, deny)) => fnv1a64(&format!(
            "override:{}:{}",
            canonical_permission_string(Some(allow)),
            canonical_permission_string(Some(deny))
        )),
    }
}

/// Ligne d'override prise en compte par la synchronisation catégorie/canal.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverrideSetRow {
    pub target_type: String,
    pub target_id: String,
    pub allow: String,
    pub deny: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OverrideSetBits {
    pub allow: String,
    pub deny: String,
}

/// Forme canonique d'un ensemble d'overrides, indexé par `type:id`.
/// Les lignes sans bit ne participent pas à la comparaison, comme upstream.
pub fn canonical_override_set(rows: &[OverrideSetRow]) -> HashMap<String, OverrideSetBits> {
    let mut set = HashMap::new();
    for row in rows {
        let allow = canonical_permission_string(Some(&row.allow));
        let deny = canonical_permission_string(Some(&row.deny));
        if allow == "0" && deny == "0" {
            continue;
        }
        set.insert(
            format!("{}:{}", row.target_type, row.target_id),
            OverrideSetBits { allow, deny },
        );
    }
    set
}

pub fn override_sets_match(a: &[OverrideSetRow], b: &[OverrideSetRow]) -> bool {
    canonical_override_set(a) == canonical_override_set(b)
}

/// Version stable de l'ensemble, identique quel que soit l'ordre des lignes.
pub fn override_set_version(rows: &[OverrideSetRow]) -> String {
    let set = canonical_override_set(rows);
    let mut keys: Vec<_> = set.keys().collect();
    keys.sort();
    let lines = keys
        .into_iter()
        .map(|key| {
            let bits = &set[key];
            format!("{key}={}/{}", bits.allow, bits.deny)
        })
        .collect::<Vec<_>>();
    fnv1a64(&format!("overrides:{}", lines.join(";")))
}

#[cfg(test)]
mod tests {
    #[test]
    fn versions_match_upstream_vectors() {
        // Calculées avec l'implémentation de `shared/src/permissions.ts` (FNV-1a 64).
        assert_eq!(
            super::role_permissions_version(Some("0")),
            "39ed472f7cc3842b"
        );
        assert_eq!(
            super::role_permissions_version(Some("1024")),
            "614b71f60107835e"
        );
        assert_eq!(super::role_permissions_version(None), "39ed472f7cc3842b"); // absent = 0
        assert_eq!(
            super::override_version(Some(("1024", "2"))),
            "f92e8d67b2e684ee"
        );
        assert_eq!(
            super::override_version(Some(("0", "0"))),
            "46ef680414f06ecd"
        );
        assert_eq!(super::override_version(None), "none");
        assert_eq!(super::canonical_permission_string(Some("01")), "0"); // non canonique = 0
    }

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

    #[test]
    fn override_sets_are_canonical_and_order_independent() {
        let a = vec![
            super::OverrideSetRow {
                target_type: "role".into(),
                target_id: "8".into(),
                allow: "1024".into(),
                deny: "0".into(),
            },
            super::OverrideSetRow {
                target_type: "member".into(),
                target_id: "3".into(),
                allow: "0".into(),
                deny: "2".into(),
            },
            super::OverrideSetRow {
                target_type: "role".into(),
                target_id: "9".into(),
                allow: "0".into(),
                deny: "0".into(),
            },
        ];
        let b = vec![a[1].clone(), a[0].clone()];
        assert!(super::override_sets_match(&a, &b));
        assert_eq!(
            super::override_set_version(&a),
            super::override_set_version(&b)
        );
        assert_eq!(super::override_set_version(&a), "4ac8abb4fe626843");
        assert_eq!(super::canonical_override_set(&a).len(), 2);
    }
}
