use crate::error::SecretsError;
#[cfg(all(not(test), target_os = "macos"))]
use crate::security_cli;

/// Stockage de jetons utilisant le keyring natif du système d'exploitation.
///
/// - Windows : Credential Manager
/// - Linux : Secret Service persistant (GNOME Keyring/KWallet) avec keyutils
/// - macOS : Keychain, par l'outil `security` (voir `security_cli`)
/// - iOS : Keychain
/// - Android : indisponible tant qu'un backend Keystore dédié n'est pas intégré
#[derive(Debug, Default)]
pub struct TokenStore {
    #[cfg(test)]
    memory: std::sync::Mutex<std::collections::HashMap<(String, String), String>>,
}

impl TokenStore {
    pub fn new() -> Self {
        Self::default()
    }

    #[cfg(test)]
    fn mock() -> Self {
        Self::default()
    }

    pub fn store_token(&self, origin: &str, token: &str) -> Result<(), SecretsError> {
        #[cfg(all(not(test), target_os = "macos"))]
        {
            security_cli::set(security_cli::PROGRAM.as_ref(), &key_user(origin), token)
        }

        #[cfg(test)]
        {
            self.memory
                .lock()
                .map_err(|error| SecretsError::Backend(error.to_string()))?
                .insert((SERVICE.into(), key_user(origin)), token.into());
            Ok(())
        }

        #[cfg(all(
            not(test),
            any(target_os = "windows", target_os = "ios", target_os = "linux")
        ))]
        {
            let entry = native_entry(SERVICE, origin)?;
            entry.set_password(token).map_err(map_keyring_error)
        }

        #[cfg(all(
            not(test),
            not(any(
                target_os = "windows",
                target_os = "macos",
                target_os = "ios",
                target_os = "linux"
            ))
        ))]
        {
            let _ = (origin, token);
            unavailable()
        }
    }

    pub fn get_token(&self, origin: &str) -> Result<Option<String>, SecretsError> {
        #[cfg(all(not(test), target_os = "macos"))]
        {
            security_cli::get(security_cli::PROGRAM.as_ref(), &key_user(origin))
        }

        #[cfg(test)]
        {
            Ok(self
                .memory
                .lock()
                .map_err(|error| SecretsError::Backend(error.to_string()))?
                .get(&(SERVICE.into(), key_user(origin)))
                .cloned())
        }

        #[cfg(all(
            not(test),
            any(target_os = "windows", target_os = "ios", target_os = "linux")
        ))]
        {
            let entry = native_entry(SERVICE, origin)?;
            match entry.get_password() {
                Ok(token) => Ok(Some(token)),
                Err(keyring::Error::NoEntry) => Ok(None),
                Err(error) => Err(map_keyring_error(error)),
            }
        }

        #[cfg(all(
            not(test),
            not(any(
                target_os = "windows",
                target_os = "macos",
                target_os = "ios",
                target_os = "linux"
            ))
        ))]
        {
            let _ = origin;
            unavailable()
        }
    }

    pub fn delete_token(&self, origin: &str) -> Result<(), SecretsError> {
        #[cfg(all(not(test), target_os = "macos"))]
        {
            security_cli::delete(security_cli::PROGRAM.as_ref(), &key_user(origin))
        }

        #[cfg(test)]
        {
            self.memory
                .lock()
                .map_err(|error| SecretsError::Backend(error.to_string()))?
                .remove(&(SERVICE.into(), key_user(origin)));
            Ok(())
        }

        #[cfg(all(
            not(test),
            any(target_os = "windows", target_os = "ios", target_os = "linux")
        ))]
        {
            let entry = native_entry(SERVICE, origin)?;
            match entry.delete_credential() {
                Ok(()) | Err(keyring::Error::NoEntry) => Ok(()),
                Err(error) => Err(map_keyring_error(error)),
            }
        }

        #[cfg(all(
            not(test),
            not(any(
                target_os = "windows",
                target_os = "macos",
                target_os = "ios",
                target_os = "linux"
            ))
        ))]
        {
            let _ = origin;
            unavailable()
        }
    }
}

#[cfg(all(
    not(test),
    any(target_os = "windows", target_os = "ios", target_os = "linux")
))]
fn native_entry(service: &str, origin: &str) -> Result<keyring::Entry, SecretsError> {
    keyring::Entry::new(service, &key_user(origin))
        .map_err(|error| SecretsError::Unavailable(error.to_string()))
}

#[cfg(all(
    not(test),
    any(target_os = "windows", target_os = "ios", target_os = "linux")
))]
fn map_keyring_error(error: keyring::Error) -> SecretsError {
    match error {
        keyring::Error::NoStorageAccess(inner) | keyring::Error::PlatformFailure(inner) => {
            SecretsError::Unavailable(inner.to_string())
        }
        other => SecretsError::Backend(other.to_string()),
    }
}

#[cfg(any(test, target_os = "windows", target_os = "ios", target_os = "linux"))]
const SERVICE: &str = "backspace-client";

/// Initialise le store par défaut. Vérifie que le keyring est disponible.
pub fn init_default_store() -> Result<TokenStore, SecretsError> {
    #[cfg(all(not(test), target_os = "macos"))]
    {
        security_cli::get(security_cli::PROGRAM.as_ref(), "home")?;
        Ok(TokenStore::new())
    }

    #[cfg(test)]
    {
        Ok(TokenStore::new())
    }

    #[cfg(all(
        not(test),
        any(target_os = "windows", target_os = "ios", target_os = "linux")
    ))]
    {
        let entry = native_entry(SERVICE, "home")
            .map_err(|error| SecretsError::Unavailable(error.to_string()))?;
        match entry.get_password() {
            Ok(_) | Err(keyring::Error::NoEntry) => {}
            Err(error) => return Err(SecretsError::Unavailable(error.to_string())),
        }
        Ok(TokenStore::new())
    }

    #[cfg(all(
        not(test),
        not(any(
            target_os = "windows",
            target_os = "macos",
            target_os = "ios",
            target_os = "linux"
        ))
    ))]
    {
        unavailable()
    }
}

/// Stocke un token dans le keyring natif pour l'origin spécifié.
pub fn store_token(origin: &str, token: &str) -> Result<(), SecretsError> {
    let store = TokenStore::new();
    store.store_token(origin, token)
}

/// Récupère un token depuis le keyring natif pour l'origin spécifié.
/// Retourne `Ok(None)` si le token n'existe pas.
pub fn get_token(origin: &str) -> Result<Option<String>, SecretsError> {
    let store = TokenStore::new();
    store.get_token(origin)
}

/// Supprime un token du keyring natif pour l'origin spécifié.
pub fn delete_token(origin: &str) -> Result<(), SecretsError> {
    let store = TokenStore::new();
    store.delete_token(origin)
}

#[cfg(any(
    test,
    target_os = "windows",
    target_os = "macos",
    target_os = "ios",
    target_os = "linux"
))]
fn key_user(origin: &str) -> String {
    if origin.is_empty() {
        "home".into()
    } else {
        origin.into()
    }
}

#[cfg(all(
    not(test),
    not(any(
        target_os = "windows",
        target_os = "macos",
        target_os = "ios",
        target_os = "linux"
    ))
))]
fn unavailable<T>() -> Result<T, SecretsError> {
    Err(SecretsError::Unavailable(
        "keyring natif non configuré pour cette plateforme".into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn init_default_store_uses_test_backend() {
        assert!(init_default_store().is_ok());
    }

    #[test]
    fn missing_token_is_none() {
        let store = TokenStore::mock();
        assert_eq!(store.get_token("missing").unwrap(), None);
    }

    #[test]
    fn stores_and_reads_token() {
        let store = TokenStore::mock();
        store.store_token("home", "token-a").unwrap();
        assert_eq!(store.get_token("home").unwrap().as_deref(), Some("token-a"));
    }

    #[test]
    fn deletes_token() {
        let store = TokenStore::mock();
        store.store_token("origin-a", "token-a").unwrap();
        store.delete_token("origin-a").unwrap();
        assert_eq!(store.get_token("origin-a").unwrap(), None);
    }

    #[test]
    fn delete_is_idempotent() {
        let store = TokenStore::mock();
        store.delete_token("absent").unwrap();
        store.delete_token("absent").unwrap();
    }

    #[test]
    fn overwrites_token() {
        let store = TokenStore::mock();
        store.store_token("origin-a", "old").unwrap();
        store.store_token("origin-a", "new").unwrap();
        assert_eq!(store.get_token("origin-a").unwrap().as_deref(), Some("new"));
    }

    #[test]
    fn isolates_origins() {
        let store = TokenStore::mock();
        store.store_token("origin-a", "token-a").unwrap();
        store.store_token("origin-b", "token-b").unwrap();
        assert_eq!(
            store.get_token("origin-a").unwrap().as_deref(),
            Some("token-a")
        );
        assert_eq!(
            store.get_token("origin-b").unwrap().as_deref(),
            Some("token-b")
        );
    }

    #[test]
    fn test_stores_are_isolated() {
        let first = TokenStore::mock();
        let second = TokenStore::mock();
        first.store_token("origin", "first").unwrap();
        second.store_token("origin", "second").unwrap();
        assert_eq!(first.get_token("origin").unwrap().as_deref(), Some("first"));
        assert_eq!(
            second.get_token("origin").unwrap().as_deref(),
            Some("second")
        );
    }
}
