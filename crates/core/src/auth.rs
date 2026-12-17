use crate::Origin;
use bs_protocol::{Secret, User};
use std::sync::{Arc, RwLock};

/// Session authentifiée : token (jamais affiché : `Secret`), utilisateur, instance.
#[derive(Clone, Debug)]
pub struct Auth {
    pub token: Secret<String>,
    pub user: User,
    pub instance: Origin,
}

/// Singleton : une seule session à la fois (mono-instance). Mémoire seulement.
#[derive(Clone, Default)]
pub struct AuthStore(Arc<RwLock<Option<Auth>>>);

impl AuthStore {
    pub fn new() -> Self {
        Self::default()
    }

    /// Remplace la session courante.
    pub fn set(&self, auth: Auth) {
        *self.0.write().unwrap() = Some(auth);
    }

    pub fn get(&self) -> Option<Auth> {
        self.0.read().unwrap().clone()
    }

    pub fn is_set(&self) -> bool {
        self.0.read().unwrap().is_some()
    }

    pub fn clear(&self) {
        *self.0.write().unwrap() = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn auth(name: &str) -> Auth {
        let user: User = serde_json::from_str(&format!(
            r#"{{"id":"1","username":"{name}","status":"online"}}"#
        ))
        .unwrap();
        Auth {
            token: Secret::new("tok-secret".into()),
            user,
            instance: Origin::new("https://example.org").unwrap(),
        }
    }

    #[test]
    fn set_get_clear() {
        let s = AuthStore::new();
        assert!(s.get().is_none() && !s.is_set());
        s.set(auth("a"));
        assert_eq!(s.get().unwrap().user.username, "a");
        s.set(auth("b")); // remplace
        assert_eq!(s.get().unwrap().user.username, "b");
        s.clear();
        assert!(s.get().is_none());
    }

    #[test]
    fn debug_hides_token() {
        assert!(!format!("{:?}", auth("a")).contains("tok-secret"));
    }
}
