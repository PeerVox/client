//! Lecture d'une invitation saisie par l'utilisateur. Reprend `parseInviteInput`
//! du client web (`packages/web/src/utils/inviteParser.ts`) :
//! - code seul : `a3f1b2c4`
//! - lien : `https://instance/join/a3f1b2c4`
//! - code qualifié : `a3f1b2c4@instance`
//!
//! Écarts volontaires, par sécurité : l'origine distante doit passer la règle
//! HTTPS du client (`Origin`), et un hôte portant identifiants, chemin, requête ou
//! fragment est refusé plutôt que normalisé en silence.
use crate::{Origin, OriginError};
use url::Url;

/// Code et, s'il vise une autre instance que la nôtre, l'origine de celle-ci.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Invite {
    pub code: String,
    pub origin: Option<Origin>,
}

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum InviteError {
    #[error("code d'invitation requis")]
    Empty,
    #[error("lien d'invitation invalide (attendu : https://instance/join/CODE)")]
    InvalidLink,
    #[error("format d'invitation invalide (attendu : CODE@domaine)")]
    InvalidQualified,
    #[error("domaine invalide dans l'invitation")]
    InvalidDomain,
    #[error("instance refusée : {0}")]
    Origin(#[from] OriginError),
}

/// `own` : l'instance courante ; une invitation qui la désigne est rendue comme un code seul.
pub fn parse_invite(input: &str, own: Option<&Origin>) -> Result<Invite, InviteError> {
    let t = input.trim();
    if t.is_empty() {
        return Err(InviteError::Empty);
    }
    let lower = t.to_ascii_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        let u = Url::parse(t).map_err(|_| InviteError::InvalidLink)?;
        let mut segs = u.path().strip_prefix("/join/").map(|r| r.split('/'));
        let code = match (
            segs.as_mut().and_then(|s| s.next()),
            segs.and_then(|mut s| s.next()),
        ) {
            (Some(c), None) if !c.is_empty() => c.to_owned(),
            _ => return Err(InviteError::InvalidLink),
        };
        let origin = Origin::new(&u.origin().ascii_serialization())?;
        return Ok(finish(code, origin, own));
    }
    if t.contains('@') && !t.contains(char::is_whitespace) {
        let (code, domain) = t.split_once('@').expect("contient @");
        if code.is_empty() || domain.is_empty() {
            return Err(InviteError::InvalidQualified);
        }
        let u = Url::parse(&format!("https://{domain}")).map_err(|_| InviteError::InvalidDomain)?;
        let bare = u.username().is_empty()
            && u.password().is_none()
            && u.path() == "/"
            && u.query().is_none()
            && u.fragment().is_none()
            && u.host_str().is_some();
        if !bare {
            return Err(InviteError::InvalidDomain);
        }
        let origin = Origin::new(&u.origin().ascii_serialization())?;
        return Ok(finish(code.to_owned(), origin, own));
    }
    Ok(Invite {
        code: t.to_owned(),
        origin: None,
    })
}

fn finish(code: String, origin: Origin, own: Option<&Origin>) -> Invite {
    let origin = (own != Some(&origin)).then_some(origin);
    Invite { code, origin }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn o(s: &str) -> Origin {
        Origin::new(s).unwrap()
    }
    fn parse(s: &str) -> Result<Invite, InviteError> {
        parse_invite(s, Some(&o("https://home.example")))
    }
    fn code(c: &str) -> Invite {
        Invite {
            code: c.into(),
            origin: None,
        }
    }
    fn remote(c: &str, origin: &str) -> Invite {
        Invite {
            code: c.into(),
            origin: Some(o(origin)),
        }
    }

    #[test]
    fn bare_code_trimmed() {
        assert_eq!(parse("  a3f1b2c4 \n").unwrap(), code("a3f1b2c4"));
    }

    #[test]
    fn url_remote_and_own_instance() {
        assert_eq!(
            parse("https://orbit.example/join/a3f1b2c4").unwrap(),
            remote("a3f1b2c4", "https://orbit.example")
        );
        assert_eq!(
            parse("https://orbit.example:8443/join/ab").unwrap(),
            remote("ab", "https://orbit.example:8443")
        );
        assert_eq!(parse("https://home.example/join/ab").unwrap(), code("ab")); // notre instance
        assert_eq!(
            parse("HTTPS://Orbit.Example/join/ab").unwrap(),
            remote("ab", "https://orbit.example")
        );
        assert_eq!(
            parse_invite("https://orbit.example/join/ab", None).unwrap(),
            remote("ab", "https://orbit.example")
        );
    }

    #[test]
    fn url_wrong_path_is_invalid() {
        for bad in [
            "https://x.example/",
            "https://x.example/join/",
            "https://x.example/join/a/b",
            "https://x.example/invite/ab",
            "https://x.example/api/spaces/invite/ab/preview",
            "https://",
        ] {
            assert_eq!(parse(bad), Err(InviteError::InvalidLink), "{bad}");
        }
    }

    #[test]
    fn plain_http_remote_is_refused_but_localhost_allowed() {
        assert!(matches!(
            parse("http://remote.example/join/ab"),
            Err(InviteError::Origin(_))
        ));
        assert_eq!(
            parse("http://localhost:3000/join/ab").unwrap(),
            remote("ab", "http://localhost:3000")
        );
    }

    #[test]
    fn qualified_code() {
        assert_eq!(
            parse("a3f1b2c4@orbit.example").unwrap(),
            remote("a3f1b2c4", "https://orbit.example")
        );
        assert_eq!(
            parse("ab@orbit.example:8443").unwrap(),
            remote("ab", "https://orbit.example:8443")
        );
        assert_eq!(parse("ab@home.example").unwrap(), code("ab")); // notre instance
        assert_eq!(parse("ab@HOME.example").unwrap(), code("ab"));
    }

    #[test]
    fn qualified_errors_and_hostile_domains() {
        assert_eq!(parse("@orbit.example"), Err(InviteError::InvalidQualified));
        assert_eq!(parse("ab@"), Err(InviteError::InvalidQualified));
        for bad in [
            "ab@evil.example/x",
            "ab@evil.example?x=1",
            "ab@evil.example#f",
            "ab@user@evil.example",
            "ab@:80",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
        // texte libre avec espace et @ : traité comme un code seul (comme le client web)
        assert_eq!(parse("salut @toi").unwrap(), code("salut @toi"));
    }

    #[test]
    fn empty_input() {
        assert_eq!(parse(""), Err(InviteError::Empty));
        assert_eq!(parse("   "), Err(InviteError::Empty));
    }
}
