//! Coffre des jetons d'instances distantes, dans le trousseau de l'OS.
//!
//! La WebView y range un petit JSON par compte (`backspace_instances_<id>`).
//! Windows limite une entrée à 2 560 octets, soit 1 280 unités UTF-16 : la
//! valeur est donc découpée. Le premier morceau porte le nombre de morceaux.

use std::sync::Mutex;

/// Marge sous la limite de Windows, préfixe du premier morceau compris.
#[cfg(not(target_os = "macos"))]
const CHUNK_UNITS: usize = 1_000;
/// macOS : `security` lit des lignes de 4096 octets, valeur encodée comprise.
#[cfg(target_os = "macos")]
const CHUNK_UNITS: usize = 800;
const MAX_CHUNKS: usize = 64;
const KEY_PREFIX: &str = "backspace_instances";

/// Une seule opération à la fois : deux écritures mêlées donneraient un JSON illisible.
static LOCK: Mutex<()> = Mutex::new(());

trait Entries {
    fn get(&mut self, name: &str) -> Result<Option<String>, String>;
    fn set(&mut self, name: &str, value: &str) -> Result<(), String>;
    fn remove(&mut self, name: &str) -> Result<(), String>;
}

struct Keyring;

impl Entries for Keyring {
    fn get(&mut self, name: &str) -> Result<Option<String>, String> {
        bs_secrets::get_token(name).map_err(|_| UNAVAILABLE.to_owned())
    }
    fn set(&mut self, name: &str, value: &str) -> Result<(), String> {
        bs_secrets::store_token(name, value).map_err(|_| UNAVAILABLE.to_owned())
    }
    fn remove(&mut self, name: &str) -> Result<(), String> {
        bs_secrets::delete_token(name).map_err(|_| UNAVAILABLE.to_owned())
    }
}

const UNAVAILABLE: &str = "Trousseau sécurisé indisponible sur cet appareil";

/// La WebView n'atteint que ses propres entrées, jamais le jeton de session.
fn check_key(key: &str) -> Result<(), String> {
    let suffix = key
        .strip_prefix(KEY_PREFIX)
        .ok_or("Clé de coffre refusée")?;
    let valid = suffix.is_empty()
        || suffix.strip_prefix('_').is_some_and(|id| {
            (1..=64).contains(&id.len())
                && id
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
        });
    valid
        .then_some(())
        .ok_or_else(|| "Clé de coffre refusée".to_owned())
}

fn entry(key: &str, index: usize) -> String {
    format!("peervox-vault:{key}:{index}")
}

fn split(value: &str) -> Vec<String> {
    let mut chunks = vec![String::new()];
    let mut units = 0;
    for c in value.chars() {
        if units + c.len_utf16() > CHUNK_UNITS {
            chunks.push(String::new());
            units = 0;
        }
        units += c.len_utf16();
        chunks.last_mut().expect("jamais vide").push(c);
    }
    chunks
}

fn head(entries: &mut impl Entries, key: &str) -> Result<Option<(usize, String)>, String> {
    Ok(entries.get(&entry(key, 0))?.and_then(|raw| {
        let (count, data) = raw.split_once(':')?;
        let count = count
            .parse()
            .ok()
            .filter(|n| (1..=MAX_CHUNKS).contains(n))?;
        Some((count, data.to_owned()))
    }))
}

fn load_from(entries: &mut impl Entries, key: &str) -> Result<Option<String>, String> {
    let Some((count, mut value)) = head(entries, key)? else {
        return Ok(None);
    };
    for index in 1..count {
        match entries.get(&entry(key, index))? {
            Some(chunk) => value.push_str(&chunk),
            None => return Ok(None),
        }
    }
    Ok(Some(value))
}

fn store_in(entries: &mut impl Entries, key: &str, value: &str) -> Result<(), String> {
    let chunks = split(value);
    if chunks.len() > MAX_CHUNKS {
        return Err("Valeur trop longue pour le coffre".to_owned());
    }
    let previous = head(entries, key)?.map_or(0, |(count, _)| count);
    // Le premier morceau en dernier : c'est lui qui rend les autres visibles.
    for (index, chunk) in chunks.iter().enumerate().skip(1) {
        entries.set(&entry(key, index), chunk)?;
    }
    entries.set(&entry(key, 0), &format!("{}:{}", chunks.len(), chunks[0]))?;
    for index in chunks.len()..previous {
        entries.remove(&entry(key, index))?;
    }
    Ok(())
}

fn delete_from(entries: &mut impl Entries, key: &str) -> Result<(), String> {
    if entries.get(&entry(key, 0))?.is_none() {
        return Ok(());
    }
    let count = head(entries, key)?.map_or(1, |(count, _)| count);
    for index in 0..count {
        entries.remove(&entry(key, index))?;
    }
    Ok(())
}

async fn run<T: Send + 'static>(
    key: String,
    action: impl FnOnce(&str) -> Result<T, String> + Send + 'static,
) -> Result<T, String> {
    check_key(&key)?;
    tokio::task::spawn_blocking(move || {
        let _guard = LOCK.lock().unwrap_or_else(|e| e.into_inner());
        action(&key)
    })
    .await
    .map_err(|_| "Accès au trousseau interrompu".to_owned())?
}

pub async fn load(key: String) -> Result<Option<String>, String> {
    run(key, |key| load_from(&mut Keyring, key)).await
}

pub async fn store(key: String, value: String) -> Result<(), String> {
    run(key, move |key| store_in(&mut Keyring, key, &value)).await
}

pub async fn delete(key: String) -> Result<(), String> {
    run(key, |key| delete_from(&mut Keyring, key)).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeMap;

    impl Entries for BTreeMap<String, String> {
        fn get(&mut self, name: &str) -> Result<Option<String>, String> {
            Ok(BTreeMap::get(self, name).cloned())
        }
        fn set(&mut self, name: &str, value: &str) -> Result<(), String> {
            assert!(
                value.encode_utf16().count() * 2 <= 2_560,
                "limite de Windows"
            );
            self.insert(name.to_owned(), value.to_owned());
            Ok(())
        }
        fn remove(&mut self, name: &str) -> Result<(), String> {
            BTreeMap::remove(self, name)
                .map(|_| ())
                .ok_or("absent".into())
        }
    }

    const KEY: &str = "backspace_instances_u1";

    #[test]
    fn longue_valeur_puis_courte_sans_reste() {
        let mut store = BTreeMap::new();
        let long = "é🦀{\"token\":1}".repeat(700);
        store_in(&mut store, KEY, &long).unwrap();
        assert!(store.len() > 5);
        assert_eq!(load_from(&mut store, KEY).unwrap(), Some(long));

        store_in(&mut store, KEY, "{}").unwrap();
        assert_eq!(store.len(), 1);
        assert_eq!(load_from(&mut store, KEY).unwrap().as_deref(), Some("{}"));

        delete_from(&mut store, KEY).unwrap();
        delete_from(&mut store, KEY).unwrap();
        assert!(store.is_empty());
        assert_eq!(load_from(&mut store, KEY).unwrap(), None);
    }

    #[test]
    fn morceau_manquant_ou_valeur_trop_longue() {
        let mut store = BTreeMap::new();
        store_in(&mut store, KEY, &"a".repeat(2_500)).unwrap();
        store.remove(&entry(KEY, 1));
        assert_eq!(load_from(&mut store, KEY).unwrap(), None);
        assert!(store_in(&mut store, KEY, &"a".repeat(CHUNK_UNITS * MAX_CHUNKS + 1)).is_err());
    }

    #[test]
    fn seules_les_cles_du_cache_d_instances_passent() {
        for ok in [
            "backspace_instances",
            "backspace_instances_u1",
            "backspace_instances_a-B_9",
        ] {
            assert!(check_key(ok).is_ok(), "{ok}");
        }
        for ko in [
            "",
            "backspace_token",
            "https://a.example",
            "backspace_instances_",
            "backspace_instancesx",
            "backspace_instances_a:1",
        ] {
            assert!(check_key(ko).is_err(), "{ko}");
        }
    }

    /// Contre le vrai trousseau, en deux processus : `PEERVOX_VAULT_TEST=store`
    /// puis `=load`. Ignoré par défaut : il faut une session de trousseau.
    #[tokio::test]
    #[ignore = "nécessite un trousseau"]
    async fn persiste_entre_deux_processus() {
        crate::state::ensure_keyring().await.unwrap();
        let key = "backspace_instances_test".to_owned();
        let value = "{\"é\":\"abc.def\"}".repeat(300);
        match std::env::var("PEERVOX_VAULT_TEST").as_deref() {
            Ok("store") => store(key, value).await.unwrap(),
            Ok("load") => {
                assert_eq!(load(key.clone()).await.unwrap(), Some(value));
                delete(key.clone()).await.unwrap();
                assert_eq!(load(key).await.unwrap(), None);
            }
            _ => panic!("PEERVOX_VAULT_TEST=store|load"),
        }
    }
}
