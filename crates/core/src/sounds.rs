//! Signaux sonores de l'interface. Inventaire repris de `docs/systems/sounds.md` : un fichier
//! `.ogg` par signal, volume global « effets » (0–200 %, 100 = neutre) × gain de base 0,8.
//! Les fichiers ne sont pas fournis ici ; la lecture relève d'un backend audio (`media`).
use crate::notify::{is_alert_allowed, AlertKind};
use bs_protocol::UserStatus;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Cue {
    Mute,
    Unmute,
    Deafen,
    Undeafen,
    CameraOn,
    CameraOff,
    UserJoin,
    UserLeave,
    Disconnect,
    CallRinging,
    CallCalling,
    StreamStarted,
    StreamEnded,
    StreamUserJoined,
    StreamUserLeft,
    Message,
}
impl Cue {
    /// Nom du fichier dans `public/sounds/` upstream.
    pub fn file(self) -> &'static str {
        match self {
            Self::Mute => "mute.ogg",
            Self::Unmute => "unmute.ogg",
            Self::Deafen => "deafen.ogg",
            Self::Undeafen => "undeafen.ogg",
            Self::CameraOn => "camera_on.ogg",
            Self::CameraOff => "camera_off.ogg",
            Self::UserJoin => "user_join.ogg",
            Self::UserLeave => "user_leave.ogg",
            Self::Disconnect => "disconnect.ogg",
            Self::CallRinging => "call_ringing.ogg",
            Self::CallCalling => "call_calling.ogg",
            Self::StreamStarted => "stream_started.ogg",
            Self::StreamEnded => "stream_ended.ogg",
            Self::StreamUserJoined => "stream_user_joined.ogg",
            Self::StreamUserLeft => "stream_user_left.ogg",
            Self::Message => "message.ogg",
        }
    }
    /// Seuls deux signaux sont des alertes soumises à Ne pas déranger.
    pub fn alert_kind(self) -> Option<AlertKind> {
        match self {
            Self::Message => Some(AlertKind::Message),
            Self::CallRinging => Some(AlertKind::IncomingCall),
            _ => None,
        }
    }
    /// Signaux en boucle tant que l'appel sonne.
    pub fn looping(self) -> bool {
        matches!(self, Self::CallRinging | Self::CallCalling)
    }
}

/// Signal prêt à jouer : fichier et gain final.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AudioCue {
    pub cue: Cue,
    pub volume: f32,
}

/// Gain de base appliqué à tout effet avant le curseur de l'utilisateur.
pub const SFX_BASE_VOLUME: f32 = 0.8;

/// Gain d'un effet pour un curseur `percent` borné à 0–200 (`getSfxVolume`).
pub fn sfx_volume(percent: u16) -> f32 {
    SFX_BASE_VOLUME * f32::from(percent.min(200)) / 100.0
}

/// Prépare un signal ; `None` si une alerte est retenue par Ne pas déranger ou si le volume
/// est nul. Les signaux qui répondent à une action de l'utilisateur ne sont jamais retenus.
pub fn plan_cue(cue: Cue, volume_percent: u16, own_status: Option<UserStatus>) -> Option<AudioCue> {
    if cue
        .alert_kind()
        .is_some_and(|k| !is_alert_allowed(k, own_status))
    {
        return None;
    }
    let volume = sfx_volume(volume_percent);
    (volume > 0.0).then_some(AudioCue { cue, volume })
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MuteState {
    pub muted: bool,
    pub deafened: bool,
}

/// Un seul signal par transition : assourdir coupe aussi le micro, donc un changement de
/// `deafened` prime sur le changement de `muted` simultané (`selectVoiceStateSound`).
pub fn voice_state_cue(prev: MuteState, next: MuteState) -> Option<Cue> {
    if prev.deafened != next.deafened {
        return Some(if next.deafened {
            Cue::Deafen
        } else {
            Cue::Undeafen
        });
    }
    if prev.muted != next.muted {
        return Some(if next.muted { Cue::Mute } else { Cue::Unmute });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    const ALL: [Cue; 16] = [
        Cue::Mute,
        Cue::Unmute,
        Cue::Deafen,
        Cue::Undeafen,
        Cue::CameraOn,
        Cue::CameraOff,
        Cue::UserJoin,
        Cue::UserLeave,
        Cue::Disconnect,
        Cue::CallRinging,
        Cue::CallCalling,
        Cue::StreamStarted,
        Cue::StreamEnded,
        Cue::StreamUserJoined,
        Cue::StreamUserLeft,
        Cue::Message,
    ];
    #[test]
    fn files_are_unique_ogg() {
        let mut names: Vec<_> = ALL.iter().map(|c| c.file()).collect();
        assert!(names.iter().all(|n| n.ends_with(".ogg")));
        names.sort();
        names.dedup();
        assert_eq!(names.len(), ALL.len());
        assert_eq!(Cue::Message.file(), "message.ogg");
    }
    #[test]
    fn only_message_and_ringing_are_alerts() {
        let alerts: Vec<_> = ALL.iter().filter(|c| c.alert_kind().is_some()).collect();
        assert_eq!(alerts, [&Cue::CallRinging, &Cue::Message]);
        assert!(
            Cue::CallRinging.looping() && Cue::CallCalling.looping() && !Cue::Message.looping()
        );
    }
    #[test]
    fn volume_scale() {
        assert!((sfx_volume(100) - 0.8).abs() < 1e-6);
        assert!((sfx_volume(200) - 1.6).abs() < 1e-6);
        assert!((sfx_volume(999) - 1.6).abs() < 1e-6);
        assert_eq!(sfx_volume(0), 0.0);
    }
    #[test]
    fn dnd_withholds_alerts_but_not_own_action_cues() {
        let dnd = Some(UserStatus::Dnd);
        assert_eq!(plan_cue(Cue::Message, 100, dnd), None);
        assert_eq!(plan_cue(Cue::CallRinging, 100, dnd), None);
        assert!(plan_cue(Cue::CallCalling, 100, dnd).is_some());
        assert!(plan_cue(Cue::Mute, 100, dnd).is_some());
        let ok = plan_cue(Cue::Message, 50, Some(UserStatus::Online)).unwrap();
        assert_eq!((ok.cue, ok.volume), (Cue::Message, sfx_volume(50)));
        assert!(plan_cue(Cue::Message, 100, None).is_some());
    }
    #[test]
    fn zero_volume_plays_nothing() {
        assert_eq!(plan_cue(Cue::Mute, 0, None), None);
    }
    #[test]
    fn voice_cue_deafen_takes_priority() {
        let st = |muted, deafened| MuteState { muted, deafened };
        assert_eq!(
            voice_state_cue(st(false, false), st(true, true)),
            Some(Cue::Deafen)
        );
        assert_eq!(
            voice_state_cue(st(true, true), st(false, false)),
            Some(Cue::Undeafen)
        );
        assert_eq!(
            voice_state_cue(st(false, false), st(true, false)),
            Some(Cue::Mute)
        );
        assert_eq!(
            voice_state_cue(st(true, false), st(false, false)),
            Some(Cue::Unmute)
        );
        assert_eq!(voice_state_cue(st(true, true), st(true, true)), None);
    }
}
