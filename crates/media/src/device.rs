//! Sélection des périphériques (micro, sortie audio, caméra).
//!
//! L'énumération réelle dépend de la plateforme (pas de backend audio/vidéo dans ce crate à ce
//! stade) : elle est derrière [`DeviceBackend`]. `None` = périphérique par défaut du système
//! (`'default'` pour l'audio et `null` pour la caméra dans le client web upstream,
//! `voiceStore.ts`). Comme upstream, un identifiant devenu introuvable retombe sur le défaut
//! ([`DeviceManager::reconcile`]). Seuls les identifiants sont sauvegardés, localement.
use serde::{Deserialize, Serialize};
use std::{fs, io, path::PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DeviceKind {
    Microphone,
    Speaker,
    Camera,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DeviceInfo {
    pub id: String,
    pub name: String,
}

/// Périphériques sélectionnés ; `None` = défaut du système.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceState {
    #[serde(default)]
    pub microphone_id: Option<String>,
    #[serde(default)]
    pub speaker_id: Option<String>,
    #[serde(default)]
    pub camera_id: Option<String>,
}

#[derive(Debug, thiserror::Error)]
pub enum DeviceError {
    #[error("énumération des périphériques : {0}")]
    Enumerate(String),
    #[error("périphérique introuvable : {0}")]
    NotFound(String),
    #[error("sauvegarde des périphériques : {0}")]
    Save(#[from] io::Error),
}

pub trait DeviceBackend {
    fn list(&self, kind: DeviceKind) -> Result<Vec<DeviceInfo>, DeviceError>;
}

pub struct DeviceManager<B: DeviceBackend> {
    backend: B,
    state: DeviceState,
    path: Option<PathBuf>,
}

impl<B: DeviceBackend> DeviceManager<B> {
    /// Sans `path`, rien n'est sauvegardé. Avec `path`, recharge l'état (fichier absent ou
    /// illisible ⇒ défauts : ce n'est qu'une préférence).
    pub fn new(backend: B, path: Option<PathBuf>) -> Self {
        let state = path
            .as_ref()
            .and_then(|p| fs::read(p).ok())
            .and_then(|b| serde_json::from_slice(&b).ok())
            .unwrap_or_default();
        Self {
            backend,
            state,
            path,
        }
    }
    pub fn state(&self) -> &DeviceState {
        &self.state
    }
    pub fn list_microphones(&self) -> Result<Vec<DeviceInfo>, DeviceError> {
        self.backend.list(DeviceKind::Microphone)
    }
    pub fn list_speakers(&self) -> Result<Vec<DeviceInfo>, DeviceError> {
        self.backend.list(DeviceKind::Speaker)
    }
    pub fn list_cameras(&self) -> Result<Vec<DeviceInfo>, DeviceError> {
        self.backend.list(DeviceKind::Camera)
    }
    pub fn set_microphone(&mut self, id: Option<&str>) -> Result<(), DeviceError> {
        self.set(DeviceKind::Microphone, id)
    }
    pub fn set_speaker(&mut self, id: Option<&str>) -> Result<(), DeviceError> {
        self.set(DeviceKind::Speaker, id)
    }
    pub fn set_camera(&mut self, id: Option<&str>) -> Result<(), DeviceError> {
        self.set(DeviceKind::Camera, id)
    }
    fn slot(&mut self, kind: DeviceKind) -> &mut Option<String> {
        match kind {
            DeviceKind::Microphone => &mut self.state.microphone_id,
            DeviceKind::Speaker => &mut self.state.speaker_id,
            DeviceKind::Camera => &mut self.state.camera_id,
        }
    }
    /// L'identifiant doit exister dans l'énumération courante ; `None` rétablit le défaut.
    fn set(&mut self, kind: DeviceKind, id: Option<&str>) -> Result<(), DeviceError> {
        if let Some(id) = id {
            if !self.backend.list(kind)?.iter().any(|d| d.id == id) {
                return Err(DeviceError::NotFound(id.to_owned()));
            }
        }
        *self.slot(kind) = id.map(str::to_owned);
        self.save()?;
        Ok(())
    }
    /// À appeler après un changement de matériel : remet au défaut les sélections disparues.
    /// Une énumération vide ou en échec n'invalide rien (permission refusée, API absente).
    /// Retourne les types réinitialisés.
    pub fn reconcile(&mut self) -> Result<Vec<DeviceKind>, DeviceError> {
        let mut reset = Vec::new();
        for kind in [
            DeviceKind::Microphone,
            DeviceKind::Speaker,
            DeviceKind::Camera,
        ] {
            let Some(id) = self.slot(kind).clone() else {
                continue;
            };
            let Ok(devs) = self.backend.list(kind) else {
                continue;
            };
            if !devs.is_empty() && !devs.iter().any(|d| d.id == id) {
                *self.slot(kind) = None;
                reset.push(kind);
            }
        }
        if !reset.is_empty() {
            self.save()?;
        }
        Ok(reset)
    }
    /// Écriture atomique (fichier temporaire puis renommage).
    fn save(&self) -> io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir)?;
        }
        let tmp = path.with_extension("tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(&self.state)?)?;
        fs::rename(tmp, path)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{cell::RefCell, collections::HashMap};

    #[derive(Default)]
    struct Fake(RefCell<HashMap<&'static str, Vec<&'static str>>>, bool);
    impl Fake {
        fn with(mic: &[&'static str], spk: &[&'static str], cam: &[&'static str]) -> Self {
            Self(
                RefCell::new(HashMap::from([
                    ("mic", mic.to_vec()),
                    ("spk", spk.to_vec()),
                    ("cam", cam.to_vec()),
                ])),
                false,
            )
        }
    }
    impl DeviceBackend for &Fake {
        fn list(&self, kind: DeviceKind) -> Result<Vec<DeviceInfo>, DeviceError> {
            if self.1 {
                return Err(DeviceError::Enumerate("refusé".into()));
            }
            let k = match kind {
                DeviceKind::Microphone => "mic",
                DeviceKind::Speaker => "spk",
                DeviceKind::Camera => "cam",
            };
            Ok(self.0.borrow()[k]
                .iter()
                .map(|i| DeviceInfo {
                    id: (*i).into(),
                    name: format!("nom {i}"),
                })
                .collect())
        }
    }
    fn tmp(name: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("bs-dev-{}-{name}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        d.join("devices.json")
    }

    #[test]
    fn lists_each_kind() {
        let f = Fake::with(&["m1", "m2"], &["s1"], &[]);
        let m = DeviceManager::new(&f, None);
        assert_eq!(m.list_microphones().unwrap().len(), 2);
        assert_eq!(m.list_speakers().unwrap()[0].name, "nom s1");
        assert!(m.list_cameras().unwrap().is_empty());
    }
    #[test]
    fn set_validates_and_default_is_none() {
        let f = Fake::with(&["m1"], &["s1"], &["c1"]);
        let mut m = DeviceManager::new(&f, None);
        assert_eq!(*m.state(), DeviceState::default());
        m.set_microphone(Some("m1")).unwrap();
        m.set_speaker(Some("s1")).unwrap();
        m.set_camera(Some("c1")).unwrap();
        assert_eq!(m.state().microphone_id.as_deref(), Some("m1"));
        assert!(matches!(
            m.set_microphone(Some("zz")),
            Err(DeviceError::NotFound(_))
        ));
        assert!(
            matches!(m.set_camera(Some("m1")), Err(DeviceError::NotFound(_))),
            "id d'un autre type"
        );
        assert_eq!(
            m.state().microphone_id.as_deref(),
            Some("m1"),
            "échec : état inchangé"
        );
        m.set_microphone(None).unwrap();
        assert_eq!(m.state().microphone_id, None);
    }
    #[test]
    fn set_fails_when_enumeration_fails() {
        let mut f = Fake::with(&["m1"], &[], &[]);
        f.1 = true;
        let mut m = DeviceManager::new(&f, None);
        assert!(matches!(
            m.set_microphone(Some("m1")),
            Err(DeviceError::Enumerate(_))
        ));
        assert!(
            m.set_microphone(None).is_ok(),
            "défaut : pas d'énumération requise"
        );
    }
    #[test]
    fn selection_is_saved_and_reloaded() {
        let p = tmp("save");
        let f = Fake::with(&["m1"], &["s1"], &["c1"]);
        let mut m = DeviceManager::new(&f, Some(p.clone()));
        m.set_microphone(Some("m1")).unwrap();
        m.set_camera(Some("c1")).unwrap();
        let again = DeviceManager::new(&f, Some(p.clone()));
        assert_eq!(
            *again.state(),
            DeviceState {
                microphone_id: Some("m1".into()),
                speaker_id: None,
                camera_id: Some("c1".into())
            }
        );
        assert!(!p.with_extension("tmp").exists());
        fs::remove_dir_all(p.parent().unwrap()).unwrap();
    }
    #[test]
    fn corrupt_or_missing_file_gives_defaults() {
        let p = tmp("corrupt");
        let f = Fake::default();
        assert_eq!(
            *DeviceManager::new(&f, Some(p.clone())).state(),
            DeviceState::default()
        );
        fs::create_dir_all(p.parent().unwrap()).unwrap();
        fs::write(&p, b"{pas du json").unwrap();
        assert_eq!(
            *DeviceManager::new(&f, Some(p.clone())).state(),
            DeviceState::default()
        );
        fs::remove_dir_all(p.parent().unwrap()).unwrap();
    }
    #[test]
    fn reconcile_resets_vanished_devices_only() {
        let p = tmp("reconcile");
        let f = Fake::with(&["m1"], &["s1"], &["c1"]);
        let mut m = DeviceManager::new(&f, Some(p.clone()));
        m.set_microphone(Some("m1")).unwrap();
        m.set_speaker(Some("s1")).unwrap();
        m.set_camera(Some("c1")).unwrap();
        *f.0.borrow_mut() =
            HashMap::from([("mic", vec!["m9"]), ("spk", vec!["s1"]), ("cam", vec![])]);
        assert_eq!(m.reconcile().unwrap(), vec![DeviceKind::Microphone]);
        assert_eq!(m.state().microphone_id, None);
        assert_eq!(m.state().speaker_id.as_deref(), Some("s1"));
        assert_eq!(
            m.state().camera_id.as_deref(),
            Some("c1"),
            "énumération vide : conservé"
        );
        assert_eq!(
            DeviceManager::new(&f, Some(p.clone()))
                .state()
                .microphone_id,
            None,
            "sauvegardé"
        );
        assert!(m.reconcile().unwrap().is_empty());
        fs::remove_dir_all(p.parent().unwrap()).unwrap();
    }
}
