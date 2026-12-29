//! Mises à jour de l'application : comparaison de versions, état, report par version.
//! Principe repris de `desktop.md` « Auto-Update » : tout cas incertain est `Manual` (un lien
//! de téléchargement marche toujours ; promettre une installation automatique qui échoue
//! en silence est pire). Aucun accès réseau ici : le flux de versions et l'installation
//! restent à brancher (voir la page « Packaging » du wiki).
use serde_json::Value;
use std::cmp::Ordering;

/// Version `MAJEUR.MINEUR.CORRECTIF[-préversion]` (préfixe `v` toléré, métadonnées `+…` ignorées).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Version {
    core: [u64; 3],
    pre: Option<String>,
}

impl Version {
    pub fn parse(s: &str) -> Option<Self> {
        let s = s.trim().strip_prefix('v').unwrap_or(s.trim());
        let s = s.split('+').next()?;
        let (core, pre) = match s.split_once('-') {
            Some((c, p)) if !p.is_empty() => (c, Some(p.to_owned())),
            Some(_) => return None,
            None => (s, None),
        };
        let mut it = core.split('.');
        let mut n = [0u64; 3];
        for slot in &mut n {
            let p = it.next()?;
            if p.is_empty() || !p.bytes().all(|b| b.is_ascii_digit()) {
                return None;
            }
            *slot = p.parse().ok()?;
        }
        it.next().is_none().then_some(Self { core: n, pre })
    }
    pub fn is_prerelease(&self) -> bool {
        self.pre.is_some()
    }
}

/// Ordre semver : une préversion précède sa version finale ; les identifiants de préversion
/// se comparent un à un (numériques < alphanumériques).
impl Ord for Version {
    fn cmp(&self, o: &Self) -> Ordering {
        self.core
            .cmp(&o.core)
            .then_with(|| match (&self.pre, &o.pre) {
                (None, None) => Ordering::Equal,
                (None, Some(_)) => Ordering::Greater,
                (Some(_), None) => Ordering::Less,
                (Some(a), Some(b)) => cmp_pre(a, b),
            })
    }
}
impl PartialOrd for Version {
    fn partial_cmp(&self, o: &Self) -> Option<Ordering> {
        Some(self.cmp(o))
    }
}

fn cmp_pre(a: &str, b: &str) -> Ordering {
    let (mut x, mut y) = (a.split('.'), b.split('.'));
    loop {
        match (x.next(), y.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(p), Some(q)) => {
                let o = match (p.parse::<u64>(), q.parse::<u64>()) {
                    (Ok(m), Ok(n)) => m.cmp(&n),
                    (Ok(_), Err(_)) => Ordering::Less,
                    (Err(_), Ok(_)) => Ordering::Greater,
                    (Err(_), Err(_)) => p.cmp(q),
                };
                if o != Ordering::Equal {
                    return o;
                }
            }
        }
    }
}

/// Une version publiée, lue dans l'objet « release » de Gitea ou GitHub (mêmes champs :
/// `tag_name`, `html_url`, `prerelease`, `draft`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Release {
    pub version: Version,
    pub tag: String,
    pub url: String,
}

impl Release {
    /// `None` pour un brouillon, une préversion, une étiquette illisible ou une URL non https.
    pub fn from_json(v: &Value) -> Option<Self> {
        let flag = |k: &str| v.get(k).and_then(Value::as_bool).unwrap_or(false);
        if flag("draft") || flag("prerelease") {
            return None;
        }
        let tag = v.get("tag_name")?.as_str()?.to_owned();
        let version = Version::parse(&tag)?;
        if version.is_prerelease() {
            return None;
        }
        let url = v.get("html_url")?.as_str()?;
        crate::embed::safe_http_url(url).filter(|u| u.starts_with("https://"))?;
        Some(Self {
            version,
            tag,
            url: url.to_owned(),
        })
    }
}

/// L'application peut-elle s'installer seule ? Toute incertitude vaut `Manual`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UpdateCapability {
    Auto,
    Manual,
}

impl UpdateCapability {
    /// `Auto` seulement pour un binaire installé par un installeur qui a laissé un reçu
    /// d'installation, hors build de développement.
    pub fn measure(is_dev_build: bool, has_install_receipt: bool) -> Self {
        if !is_dev_build && has_install_receipt {
            Self::Auto
        } else {
            Self::Manual
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UpdateStatus {
    UpToDate,
    Available(Release),
    /// L'utilisateur a reporté cette version précise (une version plus récente re-propose).
    Dismissed(Release),
}

/// Compare `current` à la dernière release. `dismissed` = dernière version reportée.
pub fn check(
    current: &Version,
    latest: Option<&Release>,
    dismissed: Option<&Version>,
) -> UpdateStatus {
    match latest {
        Some(r) if r.version > *current => {
            if dismissed.is_some_and(|d| *d >= r.version) {
                UpdateStatus::Dismissed(r.clone())
            } else {
                UpdateStatus::Available(r.clone())
            }
        }
        _ => UpdateStatus::UpToDate,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn v(s: &str) -> Version {
        Version::parse(s).unwrap()
    }
    fn rel(tag: &str) -> Release {
        Release::from_json(&json!({"tag_name":tag,"html_url":"https://git.example/r/1"})).unwrap()
    }

    #[test]
    fn parsing() {
        assert_eq!(v("v1.2.3"), v("1.2.3+build5"));
        assert!(Version::parse("1.2").is_none());
        assert!(Version::parse("1.2.3.4").is_none());
        assert!(Version::parse("1.2.x").is_none());
        assert!(Version::parse("1.2.3-").is_none());
        assert!(Version::parse("").is_none());
        assert!(Version::parse("1..3").is_none());
        assert!(Version::parse("99999999999999999999.0.0").is_none());
    }

    #[test]
    fn ordering_follows_semver() {
        let order = [
            "0.0.1",
            "0.1.0",
            "0.1.10",
            "1.0.0-alpha",
            "1.0.0-alpha.1",
            "1.0.0-alpha.beta",
            "1.0.0-beta",
            "1.0.0-beta.2",
            "1.0.0-beta.11",
            "1.0.0-rc.1",
            "1.0.0",
            "1.0.1",
            "2.0.0",
        ];
        for w in order.windows(2) {
            assert!(v(w[0]) < v(w[1]), "{} < {}", w[0], w[1]);
        }
        assert!(
            v("0.1.10") > v("0.1.9"),
            "comparaison numérique, pas lexicale"
        );
    }

    #[test]
    fn release_filters_drafts_prereleases_and_unsafe_urls() {
        let ok = json!({"tag_name":"v0.2.0","html_url":"https://git.example/r/2","prerelease":false,"draft":false});
        assert_eq!(Release::from_json(&ok).unwrap().version, v("0.2.0"));
        let with = |k: &str, val: Value| {
            let mut j = ok.clone();
            j[k] = val;
            Release::from_json(&j)
        };
        assert!(with("draft", json!(true)).is_none());
        assert!(with("prerelease", json!(true)).is_none());
        assert!(with("tag_name", json!("v0.2.0-rc.1")).is_none());
        assert!(with("tag_name", json!("nightly")).is_none());
        assert!(with("html_url", json!("http://git.example/r/2")).is_none());
        assert!(with("html_url", json!("javascript:alert(1)")).is_none());
        assert!(Release::from_json(&json!({"tag_name":"v1.0.0"})).is_none());
    }

    #[test]
    fn capability_is_manual_unless_measured_auto() {
        assert_eq!(
            UpdateCapability::measure(false, true),
            UpdateCapability::Auto
        );
        assert_eq!(
            UpdateCapability::measure(true, true),
            UpdateCapability::Manual
        );
        assert_eq!(
            UpdateCapability::measure(false, false),
            UpdateCapability::Manual
        );
    }

    #[test]
    fn check_and_dismissal_are_per_version() {
        let cur = v("0.1.0");
        let r2 = rel("v0.2.0");
        assert_eq!(
            check(&cur, Some(&r2), None),
            UpdateStatus::Available(r2.clone())
        );
        assert_eq!(
            check(&cur, Some(&r2), Some(&v("0.2.0"))),
            UpdateStatus::Dismissed(r2.clone())
        );
        let r3 = rel("v0.3.0");
        assert_eq!(
            check(&cur, Some(&r3), Some(&v("0.2.0"))),
            UpdateStatus::Available(r3)
        );
        assert_eq!(check(&v("0.2.0"), Some(&r2), None), UpdateStatus::UpToDate);
        assert_eq!(check(&v("0.3.0"), Some(&r2), None), UpdateStatus::UpToDate);
        assert_eq!(check(&cur, None, None), UpdateStatus::UpToDate);
    }
}
