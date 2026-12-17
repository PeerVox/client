//! Hiérarchie des rôles. Reprise de `packages/shared/src/permissions.ts:116-157`
//! (`topRolePosition`, `canActOnMember`, `canManageRoleAt`) : le serveur applique la règle,
//! le client ne s'en sert que pour masquer des contrôles (docs/systems/permissions.md).
//! La position d'un rôle le classe : plus haut = plus senior ; @everyone (id = id de
//! l'espace) est à 0, les autres rôles à 1 ou plus ; le rang d'un membre est la plus haute
//! position de ses rôles, 0 sans rôle.
use bs_protocol::RoleWire;

/// Place d'un membre dans la hiérarchie d'un espace.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct HierarchyStanding {
    /// Propriétaire : au-dessus de tout rôle, jamais une cible.
    pub is_owner: bool,
    /// Administrateur d'instance (`User.isAdmin`) : agit comme le propriétaire, peut être ciblé.
    pub is_instance_admin: bool,
    /// Plus haute position parmi ses rôles, @everyone exclu ; 0 sans rôle.
    pub top_position: i32,
}

/// Plus haute position parmi `roles`, @everyone (`id == space_id`) exclu ; 0 s'il n'en reste pas.
pub fn top_role_position(roles: &[RoleWire], space_id: &str) -> i32 {
    roles
        .iter()
        .filter(|r| r.id != space_id)
        .map(|r| r.position)
        .fold(0, i32::max)
}

/// `actor` peut modérer `target` (exclure, bannir, changer ses rôles…) : personne n'agit sur
/// le propriétaire ; propriétaire et admins d'instance agissent sur tous les autres ; sinon il
/// faut un rôle de rang strictement supérieur.
pub fn can_act_on_member(actor: HierarchyStanding, target: HierarchyStanding) -> bool {
    if target.is_owner {
        return false;
    }
    if actor.is_owner || actor.is_instance_admin {
        return true;
    }
    actor.top_position > target.top_position
}

/// `actor` peut créer, modifier, supprimer, attribuer ou déplacer un rôle à `role_position` :
/// seulement sous son propre rôle le plus haut, sauf propriétaire et admin d'instance.
pub fn can_manage_role_at(actor: HierarchyStanding, role_position: i32) -> bool {
    if actor.is_owner || actor.is_instance_admin {
        return true;
    }
    role_position < actor.top_position
}

#[cfg(test)]
mod tests {
    use super::*;

    fn role(id: &str, pos: i32) -> RoleWire {
        serde_json::from_value(serde_json::json!({"id":id,"spaceId":"1","name":id,"position":pos}))
            .unwrap()
    }
    fn st(top: i32) -> HierarchyStanding {
        HierarchyStanding {
            is_owner: false,
            is_instance_admin: false,
            top_position: top,
        }
    }
    const OWNER: HierarchyStanding = HierarchyStanding {
        is_owner: true,
        is_instance_admin: false,
        top_position: 0,
    };
    const ADMIN: HierarchyStanding = HierarchyStanding {
        is_owner: false,
        is_instance_admin: true,
        top_position: 0,
    };

    #[test]
    fn top_position_ignores_everyone_and_defaults_to_zero() {
        assert_eq!(top_role_position(&[], "1"), 0);
        assert_eq!(top_role_position(&[role("1", 0)], "1"), 0);
        assert_eq!(
            top_role_position(&[role("1", 99), role("5", 2), role("6", 4)], "1"),
            4
        ); // id 1 = @everyone, ignoré
    }

    #[test]
    fn nobody_acts_on_the_owner() {
        assert!(!can_act_on_member(OWNER, OWNER));
        assert!(!can_act_on_member(ADMIN, OWNER));
        assert!(!can_act_on_member(st(50), OWNER));
    }

    #[test]
    fn owner_and_instance_admin_act_on_everyone_else() {
        assert!(can_act_on_member(OWNER, st(50)));
        assert!(can_act_on_member(ADMIN, st(50)));
        assert!(can_act_on_member(OWNER, ADMIN)); // un admin d'instance peut être ciblé
    }

    #[test]
    fn others_need_a_strictly_higher_top_role() {
        assert!(can_act_on_member(st(3), st(2)));
        assert!(!can_act_on_member(st(2), st(2)));
        assert!(!can_act_on_member(st(1), st(2)));
        assert!(can_act_on_member(st(1), st(0))); // cible sans rôle
        assert!(!can_act_on_member(st(0), st(0)));
    }

    #[test]
    fn manage_role_only_below_own_top_role() {
        assert!(can_manage_role_at(st(3), 2));
        assert!(!can_manage_role_at(st(3), 3));
        assert!(!can_manage_role_at(st(3), 4));
        assert!(!can_manage_role_at(st(0), 1)); // sans rôle : rien
        assert!(can_manage_role_at(OWNER, 99) && can_manage_role_at(ADMIN, 99));
    }
}
