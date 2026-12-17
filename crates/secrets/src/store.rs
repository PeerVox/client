use crate::error::SecretsError;

/// Stockage de jetons. Aucun backend de production sécurisé n'est actuellement
/// configuré; les commandes d'authentification échouent donc de façon explicite.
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

    #[cfg(test)]
    fn store(&self, origin: &str, token: &str) -> Result<(), SecretsError> {
        self.memory
            .lock()
            .map_err(|error| SecretsError::Backend(error.to_string()))?
            .insert((SERVICE.into(), key_user(origin)), token.into());
        Ok(())
    }

    #[cfg(test)]
    fn get(&self, origin: &str) -> Result<Option<String>, SecretsError> {
        Ok(self
            .memory
            .lock()
            .map_err(|error| SecretsError::Backend(error.to_string()))?
            .get(&(SERVICE.into(), key_user(origin)))
            .cloned())
    }

    #[cfg(test)]
    fn delete(&self, origin: &str) -> Result<(), SecretsError> {
        self.memory
            .lock()
            .map_err(|error| SecretsError::Backend(error.to_string()))?
            .remove(&(SERVICE.into(), key_user(origin)));
        Ok(())
    }
}

#[cfg(test)]
const SERVICE: &str = "backspace-client";

/// Refuse l'utilisation en production tant qu'un backend OS sûr n'est pas branché.
pub fn init_default_store() -> Result<(), SecretsError> {
    Err(SecretsError::Unavailable(
        "aucun backend keyring natif n'est configuré".into(),
    ))
}

/// Les fonctions publiques échouent fermées: pas de stockage mémoire en production.
pub fn store_token(_origin: &str, _token: &str) -> Result<(), SecretsError> {
    unavailable()
}

pub fn get_token(_origin: &str) -> Result<Option<String>, SecretsError> {
    unavailable()
}

pub fn delete_token(_origin: &str) -> Result<(), SecretsError> {
    unavailable()
}

fn unavailable<T>() -> Result<T, SecretsError> {
    Err(SecretsError::Unavailable(
        "aucun backend keyring natif n'est configuré".into(),
    ))
}

#[cfg(test)]
fn key_user(origin: &str) -> String {
    if origin.is_empty() {
        "home".into()
    } else {
        origin.into()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn production_backend_is_explicitly_unavailable() {
        assert!(matches!(init_default_store(), Err(SecretsError::Unavailable(_))));
        assert!(matches!(store_token("home", "secret"), Err(SecretsError::Unavailable(_))));
        assert!(matches!(get_token("home"), Err(SecretsError::Unavailable(_))));
        assert!(matches!(delete_token("home"), Err(SecretsError::Unavailable(_))));
    }

    #[test]
    fn missing_token_is_none() {
        let store = TokenStore::mock();
        assert_eq!(store.get("missing").unwrap(), None);
    }

    #[test]
    fn stores_and_reads_token() {
        let store = TokenStore::mock();
        store.store("home", "token-a").unwrap();
        assert_eq!(store.get("home").unwrap().as_deref(), Some("token-a"));
    }

    #[test]
    fn deletes_token() {
        let store = TokenStore::mock();
        store.store("origin-a", "token-a").unwrap();
        store.delete("origin-a").unwrap();
        assert_eq!(store.get("origin-a").unwrap(), None);
    }

    #[test]
    fn delete_is_idempotent() {
        let store = TokenStore::mock();
        store.delete("absent").unwrap();
        store.delete("absent").unwrap();
    }

    #[test]
    fn overwrites_token() {
        let store = TokenStore::mock();
        store.store("origin-a", "old").unwrap();
        store.store("origin-a", "new").unwrap();
        assert_eq!(store.get("origin-a").unwrap().as_deref(), Some("new"));
    }

    #[test]
    fn isolates_origins() {
        let store = TokenStore::mock();
        store.store("origin-a", "token-a").unwrap();
        store.store("origin-b", "token-b").unwrap();
        assert_eq!(store.get("origin-a").unwrap().as_deref(), Some("token-a"));
        assert_eq!(store.get("origin-b").unwrap().as_deref(), Some("token-b"));
    }

    #[test]
    fn test_stores_are_isolated() {
        let first = TokenStore::mock();
        let second = TokenStore::mock();
        first.store("origin", "first").unwrap();
        second.store("origin", "second").unwrap();
        assert_eq!(first.get("origin").unwrap().as_deref(), Some("first"));
        assert_eq!(second.get("origin").unwrap().as_deref(), Some("second"));
    }
}
