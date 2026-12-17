//! Langue de l'application et texte des erreurs réseau montrées à l'utilisateur.
use bs_core::{describe_error, Lang, Translator};
use bs_transport::TransportError;
use std::{collections::BTreeMap, sync::OnceLock};

/// Variables d'environnement POSIX, par priorité ; `LANGUAGE` est une liste séparée par `:`.
pub fn detect_lang(get: impl Fn(&str) -> Option<String>) -> Lang {
    let tags: Vec<String> = ["LC_ALL", "LC_MESSAGES", "LANGUAGE", "LANG"]
        .iter()
        .filter_map(|k| get(k))
        .flat_map(|v| v.split(':').map(str::to_owned).collect::<Vec<_>>())
        .collect();
    Lang::detect(tags.iter().map(String::as_str))
}

pub fn translator() -> &'static Translator {
    static T: OnceLock<Translator> = OnceLock::new();
    T.get_or_init(|| Translator::new(detect_lang(|k| std::env::var(k).ok())))
}

pub fn describe(e: &TransportError) -> String {
    describe_with(translator(), e)
}

pub fn describe_with(tr: &Translator, e: &TransportError) -> String {
    let one = |k: &str, v: String| -> BTreeMap<String, String> { [(k.to_owned(), v)].into() };
    let t = |key: &str, args: BTreeMap<String, String>| tr.t(key, &args).unwrap_or_default();
    match e {
        TransportError::Api {
            code,
            message,
            details,
            ..
        } => describe_error(
            tr,
            code.as_ref().map(|c| c.0.as_str()),
            message,
            details.as_ref(),
        ),
        TransportError::RateLimited { retry_after } => t(
            "client_rate_limited",
            one("seconds", retry_after.to_string()),
        ),
        TransportError::Network(r) => t("client_network", one("reason", r.clone())),
        TransportError::AuthRejected(r) => t("client_auth_rejected", one("reason", r.clone())),
        TransportError::Decode(_) => t("client_decode", BTreeMap::new()),
        TransportError::Timeout => t("client_timeout", BTreeMap::new()),
        TransportError::Closed => t("client_closed", BTreeMap::new()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bs_protocol::ErrorCode;

    #[test]
    fn env_priority_and_language_list() {
        let env = |pairs: &'static [(&str, &str)]| {
            move |k: &str| {
                pairs
                    .iter()
                    .find(|(n, _)| *n == k)
                    .map(|(_, v)| v.to_string())
            }
        };
        assert_eq!(detect_lang(env(&[("LANG", "fr_FR.UTF-8")])), Lang::Fr);
        assert_eq!(
            detect_lang(env(&[("LC_ALL", "en_US.UTF-8"), ("LANG", "fr_FR")])),
            Lang::En
        );
        assert_eq!(
            detect_lang(env(&[("LANGUAGE", "de:fr"), ("LANG", "C")])),
            Lang::Fr
        );
        assert_eq!(detect_lang(env(&[])), Lang::En);
    }

    #[test]
    fn transport_errors_are_described_in_the_language() {
        let fr = Translator::new(Lang::Fr);
        let api = TransportError::Api {
            status: 403,
            code: Some(ErrorCode("not_space_member".into())),
            message: "Not a member".into(),
            details: None,
        };
        assert_eq!(
            describe_with(&fr, &api),
            "Vous n'êtes pas membre de cet espace."
        );
        assert_eq!(
            describe_with(&fr, &TransportError::RateLimited { retry_after: 5 }),
            "Trop de requêtes. Réessayez dans 5 s."
        );
        assert_eq!(
            describe_with(&fr, &TransportError::Network("dns".into())),
            "Erreur réseau : dns"
        );
        let en = Translator::new(Lang::En);
        assert_eq!(
            describe_with(&en, &TransportError::Timeout),
            "The server did not answer in time. Try again."
        );
        // Code absent : message serveur conservé.
        let plain = TransportError::Api {
            status: 500,
            code: None,
            message: "boom".into(),
            details: None,
        };
        assert_eq!(describe_with(&en, &plain), "boom");
        // Le détail technique du décodage n'est pas montré à l'utilisateur.
        assert!(
            !describe_with(&en, &TransportError::Decode("secret path".into())).contains("secret")
        );
    }
}
