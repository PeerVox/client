//! Trousseau macOS par l'outil d'Apple, `/usr/bin/security`.
//!
//! macOS réserve chaque élément au programme qui l'a créé, reconnu à sa signature. Sans
//! certificat Apple, celle de l'application change à chaque compilation : le trousseau demande
//! alors le mot de passe pour chaque élément. Ici c'est `security`, à la signature stable, qui
//! crée et relit les éléments. Ils restent chiffrés dans le trousseau, mais un autre programme
//! de la même session peut les lire par le même outil.
use std::{
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};

use base64::{engine::general_purpose::STANDARD, Engine as _};

use crate::error::SecretsError;

#[cfg(target_os = "macos")]
// Les tests de `TokenStore` utilisent un store mémoire et excluent les appels macOS.
#[cfg_attr(test, allow(dead_code))]
pub const PROGRAM: &str = "/usr/bin/security";
/// Nom propre à cette méthode : relire les anciens éléments redemanderait le mot de passe.
const SERVICE: &str = "chat.backspace.client";
/// Code de sortie de `security` pour un élément absent.
const NOT_FOUND: i32 = 44;
/// Début de chaque valeur : une valeur vide ferait poser une question à `security`.
const PREFIX: &str = "b64:";
/// `security -i` lit des lignes de 4096 octets au plus.
const MAX_LINE: usize = 4_000;

fn failure(action: &str, output: &Output) -> SecretsError {
    // Jamais la sortie de l'outil : elle pourrait reprendre la commande, donc le secret.
    SecretsError::Unavailable(format!("security {action} : {}", output.status))
}

fn start_error(error: std::io::Error) -> SecretsError {
    SecretsError::Unavailable(format!("security : {error}"))
}

/// Le nom est écrit tel quel dans une ligne de commande de `security -i`.
fn check_account(account: &str) -> Result<(), SecretsError> {
    let safe = |b: u8| b.is_ascii_graphic() && !matches!(b, b'\'' | b'"' | b'\\');
    if account.is_empty() || account.starts_with('-') || !account.bytes().all(safe) {
        return Err(SecretsError::Backend("nom d'élément refusé".into()));
    }
    Ok(())
}

pub fn get(program: &Path, account: &str) -> Result<Option<String>, SecretsError> {
    check_account(account)?;
    let output = Command::new(program)
        .args(["find-generic-password", "-s", SERVICE, "-a", account, "-w"])
        .stdin(Stdio::null())
        .output()
        .map_err(start_error)?;
    if output.status.code() == Some(NOT_FOUND) {
        return Ok(None);
    }
    if !output.status.success() {
        return Err(failure("lecture", &output));
    }
    let unreadable = || SecretsError::Backend("élément du trousseau illisible".into());
    let encoded = output.stdout.trim_ascii().strip_prefix(PREFIX.as_bytes());
    let bytes = STANDARD
        .decode(encoded.ok_or_else(unreadable)?)
        .map_err(|_| unreadable())?;
    String::from_utf8(bytes).map(Some).map_err(|_| unreadable())
}

pub fn set(program: &Path, account: &str, value: &str) -> Result<(), SecretsError> {
    check_account(account)?;
    // Par l'entrée standard : les arguments d'un programme sont visibles de tous.
    let line = format!(
        "add-generic-password -U -s {SERVICE} -a {account} -w {PREFIX}{}\n",
        STANDARD.encode(value)
    );
    if line.len() > MAX_LINE {
        return Err(SecretsError::Backend("valeur trop longue".into()));
    }
    let mut child = Command::new(program)
        .arg("-i")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .map_err(start_error)?;
    let written = child
        .stdin
        .take()
        .map_or(Ok(()), |mut input| input.write_all(line.as_bytes()));
    let output = child.wait_with_output().map_err(start_error)?;
    written.map_err(start_error)?;
    if !output.status.success() {
        return Err(failure("écriture", &output));
    }
    // Le mode interactif peut finir sans erreur alors que la commande a échoué.
    if get(program, account)?.as_deref() != Some(value) {
        return Err(SecretsError::Unavailable(
            "écriture refusée par le trousseau".into(),
        ));
    }
    Ok(())
}

pub fn delete(program: &Path, account: &str) -> Result<(), SecretsError> {
    check_account(account)?;
    let output = Command::new(program)
        .args(["delete-generic-password", "-s", SERVICE, "-a", account])
        .stdin(Stdio::null())
        .output()
        .map_err(start_error)?;
    if output.status.success() || output.status.code() == Some(NOT_FOUND) {
        return Ok(());
    }
    Err(failure("suppression", &output))
}

#[cfg(all(test, unix))]
mod tests {
    use std::{os::unix::fs::PermissionsExt, path::PathBuf};

    use super::*;

    /// Un faux `security` : un fichier par compte, mêmes arguments et codes de sortie.
    struct Fake(PathBuf);

    impl Fake {
        fn new(name: &str, write: &str) -> Self {
            let dir =
                std::env::temp_dir().join(format!("pv-security-{}-{name}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            let body = format!(
                r#"#!/bin/bash
cd "$(dirname "$0")" || exit 1
echo "$*" >> appels
item() {{ echo "item-${{1//\//_}}"; }}
case "$1" in
  -i) read -r cmd u s service a account w value
      [ "$cmd $u $s $a $w" = "add-generic-password -U -s -a -w" ] || exit 2
      [ "$service" = chat.backspace.client ] || exit 2
      {write} ;;
  find-generic-password) f=$(item "$5"); [ -f "$f" ] || exit 44; cat "$f" ;;
  delete-generic-password) f=$(item "$5"); [ -f "$f" ] || exit 44; rm "$f" ;;
  *) exit 2 ;;
esac
"#
            );
            let program = dir.join("security");
            std::fs::write(&program, body).unwrap();
            std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
            Self(dir)
        }

        fn program(&self) -> PathBuf {
            self.0.join("security")
        }
    }

    impl Drop for Fake {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    const WRITE: &str = r#"echo "$value" > "$(item "$account")""#;

    #[test]
    fn round_trip_keeps_any_text_and_hides_it_from_arguments() {
        let fake = Fake::new("tour", WRITE);
        let (program, account) = (fake.program(), "https://exemple.fr:8443");
        assert_eq!(get(&program, account).unwrap(), None);
        for secret in ["jeton.a-b_c", "{\"nom\":\"Zoé d'Arc\\n\"}", ""] {
            set(&program, account, secret).unwrap();
            assert_eq!(get(&program, account).unwrap().as_deref(), Some(secret));
        }
        let calls = std::fs::read_to_string(fake.0.join("appels")).unwrap();
        assert!(!calls.contains("jeton") && !calls.contains(&STANDARD.encode("jeton.a-b_c")));
        delete(&program, account).unwrap();
        delete(&program, account).unwrap();
        assert_eq!(get(&program, account).unwrap(), None);
    }

    #[test]
    fn reports_a_write_that_silently_failed() {
        let fake = Fake::new("muet", "true");
        assert!(set(&fake.program(), "home", "x").is_err());
    }

    #[test]
    fn reports_a_refused_or_missing_tool() {
        let fake = Fake::new("refus", "exit 36");
        assert!(set(&fake.program(), "home", "x").is_err());
        assert!(get(Path::new("/nulle/part/security"), "home").is_err());
    }

    #[test]
    fn refuses_what_would_break_the_command_line() {
        let fake = Fake::new("noms", WRITE);
        for account in ["", "a b", "a\nb", "a'b", "a\"b", "a\\b", "-a"] {
            assert!(set(&fake.program(), account, "x").is_err(), "{account:?}");
        }
        assert!(set(&fake.program(), "home", &"x".repeat(4_000)).is_err());
        // Le plus gros morceau du coffre (src-tauri/src/vault.rs) : 800 caractères de 3 octets.
        let account = format!("peervox-vault:backspace_instances_{}:63", "a".repeat(64));
        set(&fake.program(), &account, &"€".repeat(800)).unwrap();
    }
}
