//! Textes d'erreur localisés (`localization.md`, `i18n/errors.ts`). Le serveur n'a pas de route
//! de traduction : les catalogues sont embarqués. `en` est la source et le repli (copie du
//! catalogue `errors` d'upstream, clés = codes d'erreur serveur, interpolation `{{nom}}`) ;
//! `fr` est une traduction partielle, complétée par `en` pour les clés absentes.
//! Les clés `client_*` sont propres à ce client.
use serde_json::Value;
use std::{collections::BTreeMap, collections::HashMap, sync::Arc};

const EN: &str = include_str!("../locales/en.json");
const FR: &str = include_str!("../locales/fr.json");

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    En,
    Fr,
}

impl Lang {
    /// `fr`, `fr-CA`, `fr_FR.UTF-8` → `Fr` ; `en…` → `En` ; sinon `None`.
    pub fn resolve(tag: &str) -> Option<Self> {
        let primary = tag
            .split(['.', '@'])
            .next()?
            .split(['-', '_'])
            .next()?
            .to_ascii_lowercase();
        match primary.as_str() {
            "fr" => Some(Self::Fr),
            "en" => Some(Self::En),
            _ => None,
        }
    }
    /// Première balise reconnue, sinon l'anglais.
    pub fn detect<'a>(tags: impl IntoIterator<Item = &'a str>) -> Self {
        tags.into_iter().find_map(Self::resolve).unwrap_or_default()
    }
}

fn parse(src: &str) -> HashMap<String, String> {
    serde_json::from_str(src).unwrap_or_default()
}

#[derive(Clone)]
pub struct Translator {
    lang: Lang,
    primary: Arc<HashMap<String, String>>,
    fallback: Arc<HashMap<String, String>>,
}

impl Translator {
    pub fn new(lang: Lang) -> Self {
        let fallback = Arc::new(parse(EN));
        let primary = match lang {
            Lang::En => fallback.clone(),
            Lang::Fr => Arc::new(parse(FR)),
        };
        Self {
            lang,
            primary,
            fallback,
        }
    }
    pub fn lang(&self) -> Lang {
        self.lang
    }
    /// Texte de `key` (langue, puis anglais) avec `{{nom}}` remplacés. `None` si la clé est
    /// inconnue ou si une variable n'a pas de valeur : l'appelant choisit son repli.
    pub fn t(&self, key: &str, args: &BTreeMap<String, String>) -> Option<String> {
        let raw = self.primary.get(key).or_else(|| self.fallback.get(key))?;
        interpolate(raw, args)
    }
    pub fn has(&self, key: &str) -> bool {
        self.primary.contains_key(key) || self.fallback.contains_key(key)
    }
}

fn interpolate(raw: &str, args: &BTreeMap<String, String>) -> Option<String> {
    let mut out = String::with_capacity(raw.len());
    let mut rest = raw;
    while let Some(i) = rest.find("{{") {
        out.push_str(&rest[..i]);
        let after = &rest[i + 2..];
        let j = after.find("}}")?;
        out.push_str(args.get(after[..j].trim())?);
        rest = &after[j + 2..];
    }
    out.push_str(rest);
    Some(out)
}

/// Valeurs d'interpolation depuis `details` : chaînes, nombres, booléens, listes jointes.
pub fn args_from_details(details: Option<&BTreeMap<String, Value>>) -> BTreeMap<String, String> {
    let scalar = |v: &Value| match v {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        Value::Bool(b) => Some(b.to_string()),
        _ => None,
    };
    details
        .into_iter()
        .flatten()
        .filter_map(|(k, v)| {
            let s = match v {
                Value::Array(a) => Some(a.iter().filter_map(scalar).collect::<Vec<_>>().join(", ")),
                v => scalar(v),
            };
            s.map(|s| (k.clone(), s))
        })
        .collect()
}

/// Texte pour un code d'erreur serveur : traduction du code (si toutes ses variables sont
/// connues), sinon le `message` anglais du serveur, sinon le texte générique.
pub fn describe_error(
    tr: &Translator,
    code: Option<&str>,
    message: &str,
    details: Option<&BTreeMap<String, Value>>,
) -> String {
    if let Some(t) = code.and_then(|c| tr.t(c, &args_from_details(details))) {
        return t;
    }
    if !message.trim().is_empty() {
        return message.to_owned();
    }
    tr.t("generic", &BTreeMap::new()).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn placeholders(s: &str) -> Vec<String> {
        let mut v: Vec<String> = s
            .split("{{")
            .skip(1)
            .filter_map(|p| p.split("}}").next())
            .map(|p| p.trim().to_owned())
            .collect();
        v.sort();
        v
    }
    fn det(v: Value) -> BTreeMap<String, Value> {
        serde_json::from_value(v).unwrap()
    }

    #[test]
    fn language_resolution() {
        assert_eq!(Lang::resolve("fr_FR.UTF-8"), Some(Lang::Fr));
        assert_eq!(Lang::resolve("FR-ca"), Some(Lang::Fr));
        assert_eq!(Lang::resolve("en_US"), Some(Lang::En));
        assert_eq!(Lang::resolve("de"), None);
        assert_eq!(Lang::resolve(""), None);
        assert_eq!(Lang::resolve("C"), None);
        assert_eq!(Lang::detect(["C", "de_DE", "fr_FR"]), Lang::Fr);
        assert_eq!(Lang::detect(["C", "ru"]), Lang::En);
    }

    #[test]
    fn catalogs_are_consistent() {
        let (en, fr) = (parse(EN), parse(FR));
        assert!(en.len() > 200 && fr.len() > 50);
        for (k, v) in &fr {
            let src = en
                .get(k)
                .unwrap_or_else(|| panic!("clé fr sans source en : {k}"));
            assert_eq!(placeholders(v), placeholders(src), "variables de {k}");
        }
        for k in [
            "generic",
            "client_network",
            "client_timeout",
            "rate_limited",
        ] {
            assert!(fr.contains_key(k) && en.contains_key(k), "{k}");
        }
    }

    #[test]
    fn code_is_localized_with_details_and_falls_back_to_english() {
        let fr = Translator::new(Lang::Fr);
        let d = det(json!({"min": 8}));
        assert_eq!(
            describe_error(&fr, Some("password_too_short"), "x", Some(&d)),
            "Le mot de passe doit contenir au moins 8 caractères."
        );
        // Clé absente du catalogue fr : repli sur l'anglais, pas sur le message serveur.
        let en_only = parse(EN).get("sticker_not_found").cloned().unwrap();
        assert_eq!(
            describe_error(&fr, Some("sticker_not_found"), "srv", None),
            en_only
        );
    }

    #[test]
    fn unknown_code_or_missing_variable_uses_server_message_then_generic() {
        let fr = Translator::new(Lang::Fr);
        assert_eq!(
            describe_error(&fr, Some("code_inconnu"), "Texte serveur", None),
            "Texte serveur"
        );
        // `min` manquant : on ne montre jamais `{{min}}` à l'utilisateur.
        assert_eq!(
            describe_error(&fr, Some("password_too_short"), "Too short", None),
            "Too short"
        );
        assert_eq!(
            describe_error(&fr, None, "  ", None),
            "Une erreur est survenue."
        );
        assert_eq!(
            describe_error(&Translator::new(Lang::En), Some("nope"), "", None),
            "Something went wrong."
        );
    }

    #[test]
    fn details_values_are_stringified() {
        let d = det(
            json!({"max": 2000, "field": "gifApiKey", "allowed": ["720", "1080"], "obj": {"a": 1}}),
        );
        let a = args_from_details(Some(&d));
        assert_eq!(
            (
                a["max"].as_str(),
                a["field"].as_str(),
                a["allowed"].as_str()
            ),
            ("2000", "gifApiKey", "720, 1080")
        );
        assert!(!a.contains_key("obj"));
        let en = Translator::new(Lang::En);
        assert_eq!(
            describe_error(
                &en,
                Some("streaming_resolutions_invalid"),
                "",
                Some(&det(json!({"invalid": ["4k"], "allowed": ["720", "1080"]})))
            ),
            "These resolutions are not supported: 4k. Choose from 720, 1080."
        );
    }

    #[test]
    fn interpolation_edge_cases() {
        let a: BTreeMap<String, String> = [("x".to_owned(), "1".to_owned())].into();
        assert_eq!(
            interpolate("a {{x}} b {{ x }}", &a).as_deref(),
            Some("a 1 b 1")
        );
        assert_eq!(
            interpolate("pas de variable", &a).as_deref(),
            Some("pas de variable")
        );
        assert_eq!(interpolate("cassé {{x", &a), None);
        assert_eq!(interpolate("{{y}}", &a), None);
    }
}
