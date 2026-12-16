use crate::error::SecretsError;
use std::{
    collections::HashMap,
    sync::{Mutex, OnceLock},
};
const SERVICE: &str = "backspace-client";
type TokenMap = HashMap<(String, String), String>;
static TOKENS: OnceLock<Mutex<TokenMap>> = OnceLock::new();
fn backend() -> Result<&'static Mutex<TokenMap>, SecretsError> {
    TOKENS
        .get()
        .ok_or_else(|| SecretsError::Unavailable("backend non initialisé".into()))
}
#[derive(Debug, Default)]
pub struct TokenStore;
impl TokenStore {
    pub fn new() -> Self {
        Self
    }
}
pub fn init_default_store() -> Result<(), SecretsError> {
    TOKENS
        .set(Mutex::new(HashMap::new()))
        .map_err(|_| SecretsError::Backend("store déjà initialisé".into()))
}
pub fn init_mock_store() {
    let _ = TOKENS.set(Mutex::new(HashMap::new()));
}
pub fn store_token(origin: &str, token: &str) -> Result<(), SecretsError> {
    backend()?
        .lock()
        .map_err(|e| SecretsError::Backend(e.to_string()))?
        .insert((SERVICE.into(), key_user(origin)), token.into());
    Ok(())
}
pub fn get_token(origin: &str) -> Result<Option<String>, SecretsError> {
    Ok(backend()?
        .lock()
        .map_err(|e| SecretsError::Backend(e.to_string()))?
        .get(&(SERVICE.into(), key_user(origin)))
        .cloned())
}
pub fn delete_token(origin: &str) -> Result<(), SecretsError> {
    backend()?
        .lock()
        .map_err(|e| SecretsError::Backend(e.to_string()))?
        .remove(&(SERVICE.into(), key_user(origin)));
    Ok(())
}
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
    static LOCK: Mutex<()> = Mutex::new(());
    fn init() {
        let _g = LOCK.lock().unwrap();
        init_mock_store();
    }
    #[test]
    fn missing_is_none() {
        init();
        assert_eq!(get_token("missing").unwrap(), None)
    }
    #[test]
    fn store_and_read() {
        init();
        store_token("home", "t1").unwrap();
        assert_eq!(get_token("home").unwrap().as_deref(), Some("t1"))
    }
    #[test]
    fn delete() {
        init();
        store_token("a", "t").unwrap();
        delete_token("a").unwrap();
        assert_eq!(get_token("a").unwrap(), None)
    }
    #[test]
    fn delete_idempotent() {
        init();
        delete_token("absent").unwrap();
        delete_token("absent").unwrap()
    }
    #[test]
    fn overwrite() {
        init();
        store_token("a", "one").unwrap();
        store_token("a", "two").unwrap();
        assert_eq!(get_token("a").unwrap().as_deref(), Some("two"))
    }
    #[test]
    fn origins_isolated() {
        init();
        store_token("a", "one").unwrap();
        store_token("b", "two").unwrap();
        assert_ne!(get_token("a").unwrap(), get_token("b").unwrap())
    }
}
