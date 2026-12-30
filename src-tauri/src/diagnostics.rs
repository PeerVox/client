//! Journalisation persistante des erreurs JavaScript et de la configuration
//! ICE (RC26). Les entrées du frontend (`diagnostics_log`) sont ajoutées en
//! JSON-lines dans `diagnostics.log`, avec rotation simple quand la taille
//! dépasse la limite. Aucune commande générique filesystem n'est exposée :
//! seule cette commande étroite écrit dans le dossier de logs de l'app.

use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};
use tauri::{AppHandle, Manager};

/// Limite de taille du fichier de logs (octets). Au-delà, rotation vers
/// `diagnostics.log.1` (l'ancien est écrasé), puis fichier neuf.
const MAX_LOG_BYTES: u64 = 1_000_000;

const LOG_FILE: &str = "diagnostics.log";

/// Serialize les écritures : les commandes Tauri peuvent tourner en parallèle.
static WRITE_LOCK: Mutex<()> = Mutex::new(());

#[derive(Deserialize, Serialize)]
pub struct DiagnosticEntry {
    pub ts: String,
    pub source: String,
    pub message: String,
    #[serde(default)]
    pub detail: Option<serde_json::Value>,
}

/// Dossier de logs : `app_log_dir`, repli sur `app_config_dir` si indisponible.
fn log_dir(app: &AppHandle) -> Result<PathBuf, String> {
    match app.path().app_log_dir() {
        Ok(dir) => Ok(dir),
        Err(_) => app.path().app_config_dir().map_err(|e| e.to_string()),
    }
}

/// Rotation simple : si le fichier dépasse la limite, l'ancien `.1` est
/// écrasé par le courant et un fichier neuf commence.
fn rotate_if_needed(path: &Path) -> Result<(), String> {
    let meta = match fs::metadata(path) {
        Ok(meta) => meta,
        Err(_) => return Ok(()),
    };
    if meta.len() <= MAX_LOG_BYTES {
        return Ok(());
    }
    let rotated = path.with_extension("log.1");
    fs::rename(path, rotated).map_err(|e| e.to_string())
}

/// Ajoute une entrée en JSON-lines. Logique pure, testable sans AppHandle.
fn append_entry(path: &Path, entry: &DiagnosticEntry) -> Result<(), String> {
    let lock = WRITE_LOCK.lock().map_err(|e| e.to_string())?;
    rotate_if_needed(path)?;
    let line = serde_json::to_string(entry).map_err(|e| e.to_string())?;
    let mut file = fs::OpenOptions::new()
        .create(true)
        .append(true)
        .open(path)
        .map_err(|e| e.to_string())?;
    use std::io::Write;
    writeln!(file, "{line}").map_err(|e| e.to_string())?;
    drop(lock);
    Ok(())
}

/// Entrée écrite par le shell lui-même. L'heure est en secondes depuis 1970.
#[cfg(desktop)]
pub fn record(app: &AppHandle, source: &str, message: &str) {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    let entry = DiagnosticEntry {
        ts: now.to_string(),
        source: source.to_owned(),
        message: message.to_owned(),
        detail: None,
    };
    let _ = write(app, &entry);
}

fn write(app: &AppHandle, entry: &DiagnosticEntry) -> Result<(), String> {
    let dir = log_dir(app)?;
    fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    append_entry(&dir.join(LOG_FILE), entry)
}

/// Écriture dans le pool bloquant : une commande synchrone tourne sur le thread principal, qui
/// porte l'interface, et `command(async)` sur une fonction synchrone bloque un thread du
/// runtime async. Une rafale d'erreurs JavaScript ferait autant d'écritures disque bloquantes.
#[tauri::command]
pub async fn diagnostics_log(app: AppHandle, entry: DiagnosticEntry) -> Result<(), String> {
    tauri::async_runtime::spawn_blocking(move || write(&app, &entry))
        .await
        .map_err(|e| e.to_string())?
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;

    fn entry(ts: &str) -> DiagnosticEntry {
        DiagnosticEntry {
            ts: ts.to_string(),
            source: "rtc".to_string(),
            message: "config avant traitement".to_string(),
            detail: None,
        }
    }

    #[test]
    fn append_ecrire_des_lignes_json() {
        let dir = std::env::temp_dir().join("bs-diag-append");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(LOG_FILE);

        append_entry(&path, &entry("2026-12-21T00:00:00Z")).unwrap();
        append_entry(&path, &entry("2026-12-21T00:00:01Z")).unwrap();

        let content = fs::read_to_string(&path).unwrap();
        let lines: Vec<&str> = content.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("\"ts\":\"2026-12-21T00:00:00Z\""));
        assert!(lines[1].contains("\"ts\":\"2026-12-21T00:00:01Z\""));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rotation_quand_limite_depassée() {
        let dir = std::env::temp_dir().join("bs-diag-rotate");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(LOG_FILE);

        // Remplir au-delà de la limite.
        let mut file = fs::File::create(&path).unwrap();
        let chunk = "x".repeat(MAX_LOG_BYTES as usize);
        writeln!(file, "{chunk}").unwrap();
        drop(file);

        append_entry(&path, &entry("2026-12-21T00:00:02Z")).unwrap();

        assert!(path.with_extension("log.1").exists());
        let content = fs::read_to_string(&path).unwrap();
        assert_eq!(content.lines().count(), 1);
        assert!(content.contains("2026-12-21T00:00:02Z"));

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn pas_de_rotation_sous_la_limite() {
        let dir = std::env::temp_dir().join("bs-diag-norotate");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let path = dir.join(LOG_FILE);

        append_entry(&path, &entry("2026-12-21T00:00:00Z")).unwrap();
        assert!(!path.with_extension("log.1").exists());

        let _ = fs::remove_dir_all(&dir);
    }
}
