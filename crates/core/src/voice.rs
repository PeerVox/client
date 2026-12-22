//! État vocal (présence par salon, indicateurs, restrictions d'espace) et gating de la
//! modération voix. Le serveur reste l'autorité : le client ne fait que refléter les
//! événements `voice_*` et masquer/refuser localement ce qui sera de toute façon refusé.
use crate::{can_act_on_member, channel::ChannelKind, Channel, ChannelStore, HierarchyStanding};
use bs_protocol::{
    permissions::bit, ClientEvent, PermissionBits, Snowflake, SpaceVoiceFlags, VoiceFlags,
};
use std::{
    collections::HashMap,
    sync::{Arc, RwLock},
};

/// Participant vocal. `muted`/`deafened` sont les valeurs effectives envoyées par le serveur
/// (restrictions d'espace déjà appliquées).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VoiceState {
    pub user_id: Snowflake,
    pub channel_id: Snowflake,
    pub muted: bool,
    pub deafened: bool,
    pub camera_on: bool,
    pub screen_sharing: bool,
}

/// Restrictions persistantes (`space_muted`/`space_deafened`) ou dérivées de `SPEAK`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Restrictions {
    pub space_muted: bool,
    pub space_deafened: bool,
    pub permission_muted: bool,
}

#[derive(Default)]
struct Inner {
    users: HashMap<Snowflake, VoiceState>,
    restrictions: HashMap<(Snowflake, Snowflake), Restrictions>,
}

#[derive(Clone, Default)]
pub struct VoiceStore(Arc<RwLock<Inner>>);

fn sf(s: &str) -> Option<Snowflake> {
    Snowflake::parse(s).ok()
}
fn state(user_id: Snowflake, channel_id: Snowflake, f: VoiceFlags) -> VoiceState {
    VoiceState {
        user_id,
        channel_id,
        muted: f.is_muted,
        deafened: f.is_deafened,
        camera_on: f.is_camera_on,
        screen_sharing: f.is_screen_sharing,
    }
}

impl VoiceStore {
    pub fn new() -> Self {
        Self::default()
    }
    pub fn clear(&self) {
        let mut g = self.0.write().unwrap();
        g.users.clear();
        g.restrictions.clear();
    }
    /// Entrée dans un salon (nouvel état, ou déplacement en conservant les indicateurs).
    pub fn join(&self, user: Snowflake, channel: Snowflake) {
        let mut g = self.0.write().unwrap();
        g.users
            .entry(user)
            .and_modify(|s| s.channel_id = channel)
            .or_insert_with(|| state(user, channel, VoiceFlags::default()));
    }
    /// Sortie de `channel` ; sans effet si l'utilisateur est déjà ailleurs (un `leave` de
    /// l'ancien salon arrive avant le `join` du nouveau lors d'un déplacement, mais un
    /// message tardif ne doit pas effacer la nouvelle présence).
    pub fn leave(&self, user: Snowflake, channel: Snowflake) -> bool {
        let mut g = self.0.write().unwrap();
        if g.users.get(&user).is_some_and(|s| s.channel_id == channel) {
            g.users.remove(&user);
            true
        } else {
            false
        }
    }
    pub fn set_flags(&self, user: Snowflake, channel: Snowflake, f: VoiceFlags) {
        self.0
            .write()
            .unwrap()
            .users
            .insert(user, state(user, channel, f));
    }
    pub fn get(&self, user: Snowflake) -> Option<VoiceState> {
        self.0.read().unwrap().users.get(&user).copied()
    }
    /// Participants d'un salon, triés par ID.
    pub fn channel_users(&self, channel: Snowflake) -> Vec<VoiceState> {
        let mut v: Vec<_> = self
            .0
            .read()
            .unwrap()
            .users
            .values()
            .filter(|s| s.channel_id == channel)
            .copied()
            .collect();
        v.sort_by_key(|s| s.user_id);
        v
    }
    pub fn restrictions(&self, space: Snowflake, user: Snowflake) -> Restrictions {
        self.0
            .read()
            .unwrap()
            .restrictions
            .get(&(space, user))
            .copied()
            .unwrap_or_default()
    }
    pub fn update_restrictions(
        &self,
        space: Snowflake,
        user: Snowflake,
        f: impl FnOnce(&mut Restrictions),
    ) {
        let mut g = self.0.write().unwrap();
        let r = g.restrictions.entry((space, user)).or_default();
        f(r);
        if *r == Restrictions::default() {
            g.restrictions.remove(&(space, user));
        }
    }
    /// Instantané `ready` : remplace toute la présence et les restrictions.
    pub fn replace_all(
        &self,
        voice_states: &std::collections::BTreeMap<String, Vec<String>>,
        user_states: &std::collections::BTreeMap<String, VoiceFlags>,
        space_flags: &std::collections::BTreeMap<String, SpaceVoiceFlags>,
    ) {
        self.clear();
        self.merge_snapshot(voice_states, user_states, space_flags, &[]);
    }
    /// Instantané `space_voice_state` : remplace la présence des salons `space_channels` et les
    /// restrictions listées ; la voix des autres espaces est conservée.
    pub fn replace_space(
        &self,
        space: Snowflake,
        space_channels: &[Snowflake],
        voice_states: &std::collections::BTreeMap<String, Vec<String>>,
        user_states: &std::collections::BTreeMap<String, VoiceFlags>,
        space_flags: &std::collections::BTreeMap<String, SpaceVoiceFlags>,
    ) {
        {
            let mut g = self.0.write().unwrap();
            g.users
                .retain(|_, s| !space_channels.contains(&s.channel_id));
            g.restrictions.retain(|(sp, _), _| *sp != space);
        }
        self.merge_snapshot(voice_states, user_states, space_flags, space_channels);
    }
    fn merge_snapshot(
        &self,
        voice_states: &std::collections::BTreeMap<String, Vec<String>>,
        user_states: &std::collections::BTreeMap<String, VoiceFlags>,
        space_flags: &std::collections::BTreeMap<String, SpaceVoiceFlags>,
        only_channels: &[Snowflake],
    ) {
        let mut g = self.0.write().unwrap();
        for (ch, users) in voice_states {
            let Some(ch) = sf(ch) else { continue };
            if !only_channels.is_empty() && !only_channels.contains(&ch) {
                continue;
            }
            for u in users {
                if let Some(u) = sf(u) {
                    let f = user_states.get(&u.to_string()).copied().unwrap_or_default();
                    g.users.insert(u, state(u, ch, f));
                }
            }
        }
        // Clés `{spaceId}:{userId}` (handler.ts:572).
        for (k, f) in space_flags {
            let Some((sp, u)) = k.split_once(':') else {
                continue;
            };
            if let (Some(sp), Some(u)) = (sf(sp), sf(u)) {
                let r = Restrictions {
                    space_muted: f.space_muted,
                    space_deafened: f.space_deafened,
                    permission_muted: f.permission_muted,
                };
                if r != Restrictions::default() {
                    g.restrictions.insert((sp, u), r);
                }
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VoiceError {
    /// Salon inconnu ou non vocal.
    NotVoiceChannel,
    /// Permission manquante (nom du bit).
    Missing(&'static str),
    /// L'utilisateur visé n'est pas dans un salon vocal.
    TargetNotInVoice,
    /// Action refusée sur soi-même (mute, deafen, disconnect).
    SelfTarget,
    /// Hiérarchie des rôles (`role_hierarchy`).
    Hierarchy,
    /// Salon cible d'un déplacement : autre espace, non vocal ou déjà le salon courant.
    InvalidMoveTarget,
}

fn need(
    perms: Option<PermissionBits>,
    required: u64,
    name: &'static str,
) -> Result<(), VoiceError> {
    // Permissions inconnues : on laisse le serveur trancher (cf. `gate.rs`).
    if perms.is_none_or(|p| p.has(required)) {
        Ok(())
    } else {
        Err(VoiceError::Missing(name))
    }
}
fn perms_of(ch: &Channel) -> Option<PermissionBits> {
    crate::channel_permissions(ch)
}

/// `voice_join` : le salon doit être vocal et `CONNECT` ne pas être refusé,
/// sauf si le serveur a marqué un accès vocal temporaire après un déplacement.
pub fn join_event(channels: &ChannelStore, channel: Snowflake) -> Result<ClientEvent, VoiceError> {
    let ch = channels
        .get(channel)
        .filter(|c| c.kind == ChannelKind::Voice)
        .ok_or(VoiceError::NotVoiceChannel)?;
    if !ch.voice_access_only {
        need(perms_of(&ch), bit::CONNECT, "CONNECT")?;
    }
    Ok(ClientEvent::VoiceJoin {
        channel_id: channel.to_string(),
    })
}

pub fn leave_event() -> ClientEvent {
    ClientEvent::VoiceLeave
}

/// `voice_status` : état local souhaité (le serveur force mute/deafen si restrictions).
pub fn status_event(f: VoiceFlags) -> ClientEvent {
    ClientEvent::VoiceStatus {
        is_muted: f.is_muted,
        is_deafened: f.is_deafened,
        is_camera_on: f.is_camera_on,
        is_screen_sharing: f.is_screen_sharing,
    }
}

/// Contexte de modération : qui agit, et ce que l'on sait de la présence et des salons.
pub struct Moderation<'a> {
    pub voice: &'a VoiceStore,
    pub channels: &'a ChannelStore,
    pub me: Snowflake,
    pub actor: HierarchyStanding,
}
impl Moderation<'_> {
    /// Salon courant de la cible, avec les permissions de l'acteur sur ce salon (celles que
    /// le serveur évalue : `hasPermission(…, targetRoom.roomId)`).
    fn target_channel(&self, target: Snowflake) -> Result<Channel, VoiceError> {
        let st = self.voice.get(target).ok_or(VoiceError::TargetNotInVoice)?;
        self.channels
            .get(st.channel_id)
            .filter(|c| c.kind == ChannelKind::Voice)
            .ok_or(VoiceError::TargetNotInVoice)
    }
    fn hierarchy(&self, target: Snowflake, standing: HierarchyStanding) -> Result<(), VoiceError> {
        if target == self.me || can_act_on_member(self.actor, standing) {
            Ok(())
        } else {
            Err(VoiceError::Hierarchy)
        }
    }
    fn not_self(&self, target: Snowflake) -> Result<(), VoiceError> {
        if target == self.me {
            Err(VoiceError::SelfTarget)
        } else {
            Ok(())
        }
    }
    /// `voice_space_mute` (`MUTE_MEMBERS`).
    pub fn mute(
        &self,
        target: Snowflake,
        standing: HierarchyStanding,
        muted: bool,
    ) -> Result<ClientEvent, VoiceError> {
        let ch = self.target_channel(target)?;
        need(perms_of(&ch), bit::MUTE_MEMBERS, "MUTE_MEMBERS")?;
        self.not_self(target)?;
        self.hierarchy(target, standing)?;
        Ok(ClientEvent::VoiceSpaceMute {
            user_id: target.to_string(),
            muted,
        })
    }
    /// `voice_space_deafen` (`DEAFEN_MEMBERS`).
    pub fn deafen(
        &self,
        target: Snowflake,
        standing: HierarchyStanding,
        deafened: bool,
    ) -> Result<ClientEvent, VoiceError> {
        let ch = self.target_channel(target)?;
        need(perms_of(&ch), bit::DEAFEN_MEMBERS, "DEAFEN_MEMBERS")?;
        self.not_self(target)?;
        self.hierarchy(target, standing)?;
        Ok(ClientEvent::VoiceSpaceDeafen {
            user_id: target.to_string(),
            deafened,
        })
    }
    /// `voice_move` (`MOVE_MEMBERS` sur le salon courant de la cible ; la cible du déplacement
    /// doit être un autre salon vocal du même espace).
    pub fn move_to(
        &self,
        target: Snowflake,
        standing: HierarchyStanding,
        dest: Snowflake,
    ) -> Result<ClientEvent, VoiceError> {
        let ch = self.target_channel(target)?;
        need(perms_of(&ch), bit::MOVE_MEMBERS, "MOVE_MEMBERS")?;
        self.hierarchy(target, standing)?;
        let ok = self.channels.get(dest).is_some_and(|d| {
            d.kind == ChannelKind::Voice && d.space_id == ch.space_id && d.id != ch.id
        });
        if !ok {
            return Err(VoiceError::InvalidMoveTarget);
        }
        Ok(ClientEvent::VoiceMove {
            user_id: target.to_string(),
            target_channel_id: dest.to_string(),
        })
    }
    /// `voice_disconnect` (`DISCONNECT_MEMBERS`).
    pub fn disconnect(
        &self,
        target: Snowflake,
        standing: HierarchyStanding,
    ) -> Result<ClientEvent, VoiceError> {
        let ch = self.target_channel(target)?;
        need(perms_of(&ch), bit::DISCONNECT_MEMBERS, "DISCONNECT_MEMBERS")?;
        self.not_self(target)?;
        self.hierarchy(target, standing)?;
        Ok(ClientEvent::VoiceDisconnect {
            user_id: target.to_string(),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    fn s(n: u64) -> Snowflake {
        Snowflake::parse(&n.to_string()).unwrap()
    }
    fn vch(id: u64, space: u64, perms: Option<u64>) -> Channel {
        Channel {
            id: s(id),
            space_id: s(space),
            name: "v".into(),
            kind: ChannelKind::Voice,
            position: 0,
            permissions: perms,
            voice_access_only: false,
        }
    }
    fn standing(top: i32) -> HierarchyStanding {
        HierarchyStanding {
            is_owner: false,
            is_instance_admin: false,
            top_position: top,
        }
    }
    fn flags(m: bool, d: bool) -> VoiceFlags {
        VoiceFlags {
            is_muted: m,
            is_deafened: d,
            ..Default::default()
        }
    }

    #[test]
    fn join_leave_and_stale_leave() {
        let v = VoiceStore::new();
        v.join(s(7), s(5));
        assert_eq!(v.get(s(7)).unwrap().channel_id, s(5));
        v.join(s(7), s(6)); // déplacement
        assert!(
            !v.leave(s(7), s(5)),
            "leave tardif de l'ancien salon ignoré"
        );
        assert_eq!(v.channel_users(s(6)).len(), 1);
        assert!(v.leave(s(7), s(6)));
        assert!(v.get(s(7)).is_none());
    }
    #[test]
    fn flags_survive_move_and_are_replaced_by_status() {
        let v = VoiceStore::new();
        v.join(s(7), s(5));
        v.set_flags(s(7), s(5), flags(true, false));
        v.join(s(7), s(6));
        let st = v.get(s(7)).unwrap();
        assert!(st.muted && st.channel_id == s(6));
        v.set_flags(s(7), s(6), flags(false, true));
        let st = v.get(s(7)).unwrap();
        assert!(!st.muted && st.deafened);
    }
    #[test]
    fn restrictions_cleaned_when_default() {
        let v = VoiceStore::new();
        v.update_restrictions(s(1), s(7), |r| r.space_muted = true);
        assert!(v.restrictions(s(1), s(7)).space_muted);
        v.update_restrictions(s(1), s(7), |r| r.space_muted = false);
        assert_eq!(v.restrictions(s(1), s(7)), Restrictions::default());
    }
    #[test]
    fn replace_all_and_replace_space() {
        let v = VoiceStore::new();
        let vs = BTreeMap::from([("5".to_string(), vec!["7".to_string()])]);
        let us = BTreeMap::from([("7".to_string(), flags(true, false))]);
        let sp = BTreeMap::from([(
            "1:7".to_string(),
            SpaceVoiceFlags {
                space_muted: true,
                ..Default::default()
            },
        )]);
        v.replace_all(&vs, &us, &sp);
        assert!(v.get(s(7)).unwrap().muted);
        assert!(v.restrictions(s(1), s(7)).space_muted);
        // Autre espace : présence conservée ; l'espace 1 est remplacé (7 a quitté le salon 5).
        v.join(s(8), s(50));
        v.replace_space(
            s(1),
            &[s(5)],
            &BTreeMap::new(),
            &BTreeMap::new(),
            &BTreeMap::new(),
        );
        assert!(v.get(s(7)).is_none());
        assert!(v.get(s(8)).is_some());
        assert_eq!(v.restrictions(s(1), s(7)), Restrictions::default());
    }

    #[test]
    fn join_event_gating() {
        let c = ChannelStore::new();
        c.upsert(vch(5, 1, Some(bit::CONNECT)));
        c.upsert(vch(6, 1, Some(bit::VIEW_CHANNEL)));
        c.upsert(vch(7, 1, None));
        c.upsert(Channel {
            kind: ChannelKind::Text,
            ..vch(8, 1, None)
        });
        assert!(
            matches!(join_event(&c, s(5)), Ok(ClientEvent::VoiceJoin { channel_id }) if channel_id == "5")
        );
        assert_eq!(
            join_event(&c, s(6)).unwrap_err(),
            VoiceError::Missing("CONNECT")
        );
        assert!(
            join_event(&c, s(7)).is_ok(),
            "permissions inconnues : le serveur tranche"
        );
        assert_eq!(
            join_event(&c, s(8)).unwrap_err(),
            VoiceError::NotVoiceChannel
        );
        assert_eq!(
            join_event(&c, s(99)).unwrap_err(),
            VoiceError::NotVoiceChannel
        );
    }

    #[test]
    fn voice_move_access_allows_reconnect_without_text_permissions() {
        let channels = ChannelStore::new();
        channels.upsert(Channel {
            voice_access_only: true,
            ..vch(5, 1, Some(0))
        });
        assert!(matches!(
            join_event(&channels, s(5)),
            Ok(ClientEvent::VoiceJoin { channel_id }) if channel_id == "5"
        ));
    }
    #[test]
    fn status_and_leave_events() {
        assert!(matches!(leave_event(), ClientEvent::VoiceLeave));
        assert!(matches!(
            status_event(flags(true, true)),
            ClientEvent::VoiceStatus {
                is_muted: true,
                is_deafened: true,
                ..
            }
        ));
    }

    struct Fx {
        voice: VoiceStore,
        channels: ChannelStore,
    }
    fn fx(perms: u64) -> Fx {
        let f = Fx {
            voice: VoiceStore::new(),
            channels: ChannelStore::new(),
        };
        f.channels.upsert(vch(5, 1, Some(perms)));
        f.channels.upsert(vch(6, 1, Some(0)));
        f.channels.upsert(vch(60, 2, Some(0)));
        f.voice.join(s(9), s(5)); // cible dans le salon 5
        f
    }
    fn m(f: &Fx, actor: HierarchyStanding) -> Moderation<'_> {
        Moderation {
            voice: &f.voice,
            channels: &f.channels,
            me: s(1),
            actor,
        }
    }

    #[test]
    fn moderation_requires_permissions() {
        let f = fx(bit::VIEW_CHANNEL);
        let md = m(&f, standing(5));
        assert_eq!(
            md.mute(s(9), standing(1), true).unwrap_err(),
            VoiceError::Missing("MUTE_MEMBERS")
        );
        assert_eq!(
            md.deafen(s(9), standing(1), true).unwrap_err(),
            VoiceError::Missing("DEAFEN_MEMBERS")
        );
        assert_eq!(
            md.move_to(s(9), standing(1), s(6)).unwrap_err(),
            VoiceError::Missing("MOVE_MEMBERS")
        );
        assert_eq!(
            md.disconnect(s(9), standing(1)).unwrap_err(),
            VoiceError::Missing("DISCONNECT_MEMBERS")
        );
    }
    #[test]
    fn moderation_builds_events() {
        let all =
            bit::MUTE_MEMBERS | bit::DEAFEN_MEMBERS | bit::MOVE_MEMBERS | bit::DISCONNECT_MEMBERS;
        let f = fx(all);
        let md = m(&f, standing(5));
        assert!(
            matches!(md.mute(s(9), standing(1), true), Ok(ClientEvent::VoiceSpaceMute { user_id, muted: true }) if user_id == "9")
        );
        assert!(matches!(
            md.deafen(s(9), standing(1), false),
            Ok(ClientEvent::VoiceSpaceDeafen {
                deafened: false,
                ..
            })
        ));
        assert!(
            matches!(md.move_to(s(9), standing(1), s(6)), Ok(ClientEvent::VoiceMove { target_channel_id, .. }) if target_channel_id == "6")
        );
        assert!(matches!(
            md.disconnect(s(9), standing(1)),
            Ok(ClientEvent::VoiceDisconnect { .. })
        ));
    }
    #[test]
    fn administrator_passes_all_gates() {
        let f = fx(bit::ADMINISTRATOR);
        assert!(m(&f, standing(5)).disconnect(s(9), standing(1)).is_ok());
    }
    #[test]
    fn hierarchy_blocks_equal_or_higher_but_not_owner_or_self_move() {
        let f = fx(bit::MUTE_MEMBERS | bit::MOVE_MEMBERS);
        assert_eq!(
            m(&f, standing(3))
                .mute(s(9), standing(3), true)
                .unwrap_err(),
            VoiceError::Hierarchy
        );
        assert_eq!(
            m(&f, standing(3))
                .mute(s(9), standing(4), true)
                .unwrap_err(),
            VoiceError::Hierarchy
        );
        let owner = HierarchyStanding {
            is_owner: true,
            ..standing(0)
        };
        assert!(m(&f, owner).mute(s(9), standing(9), true).is_ok());
        assert_eq!(
            m(&f, owner)
                .mute(
                    s(9),
                    HierarchyStanding {
                        is_owner: true,
                        ..standing(0)
                    },
                    true
                )
                .unwrap_err(),
            VoiceError::Hierarchy
        );
        // Se déplacer soi-même : pas de contrôle de hiérarchie.
        f.voice.join(s(1), s(5));
        assert!(m(&f, standing(0)).move_to(s(1), standing(0), s(6)).is_ok());
    }
    #[test]
    fn self_target_refused_for_mute_deafen_disconnect() {
        let f = fx(u64::MAX >> 40);
        f.voice.join(s(1), s(5));
        let md = m(&f, standing(5));
        assert_eq!(
            md.mute(s(1), standing(5), true).unwrap_err(),
            VoiceError::SelfTarget
        );
        assert_eq!(
            md.deafen(s(1), standing(5), true).unwrap_err(),
            VoiceError::SelfTarget
        );
        assert_eq!(
            md.disconnect(s(1), standing(5)).unwrap_err(),
            VoiceError::SelfTarget
        );
    }
    #[test]
    fn target_must_be_in_voice() {
        let f = fx(u64::MAX >> 40);
        assert_eq!(
            m(&f, standing(5))
                .mute(s(42), standing(1), true)
                .unwrap_err(),
            VoiceError::TargetNotInVoice
        );
    }
    #[test]
    fn move_target_validation() {
        let f = fx(bit::MOVE_MEMBERS);
        let md = m(&f, standing(5));
        assert_eq!(
            md.move_to(s(9), standing(1), s(5)).unwrap_err(),
            VoiceError::InvalidMoveTarget,
            "même salon"
        );
        assert_eq!(
            md.move_to(s(9), standing(1), s(60)).unwrap_err(),
            VoiceError::InvalidMoveTarget,
            "autre espace"
        );
        assert_eq!(
            md.move_to(s(9), standing(1), s(99)).unwrap_err(),
            VoiceError::InvalidMoveTarget,
            "inconnu"
        );
    }
}
