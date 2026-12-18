use url::Url;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Origin(String);

#[derive(thiserror::Error, Debug, PartialEq, Eq)]
pub enum OriginError {
    #[error("URL invalide : {0}")]
    Invalid(String),
    #[error("schéma requis : https (sauf localhost)")]
    InvalidScheme,
}

impl Origin {
    /// Normalise une URL d'instance en exigeant HTTPS hors localhost.
    pub fn new(url: &str) -> Result<Self, OriginError> {
        let parsed = Url::parse(url).map_err(|error| OriginError::Invalid(error.to_string()))?;
        let local = matches!(parsed.host_str(), Some("localhost" | "127.0.0.1"));
        if parsed.scheme() != "https" && !(parsed.scheme() == "http" && local) {
            return Err(OriginError::InvalidScheme);
        }
        let normalized = parsed.as_str().trim_end_matches('/').to_owned();
        Ok(Self(normalized))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Display for Origin {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn valid_https_url() {
        assert_eq!(
            Origin::new("https://example.com").unwrap().as_str(),
            "https://example.com"
        );
    }

    #[test]
    fn strips_trailing_slash() {
        assert_eq!(
            Origin::new("https://example.com/").unwrap().as_str(),
            "https://example.com"
        );
    }

    #[test]
    fn localhost_allowed_http() {
        assert_eq!(
            Origin::new("http://localhost:8080").unwrap().as_str(),
            "http://localhost:8080"
        );
    }

    #[test]
    fn localhost_https_ok() {
        assert_eq!(
            Origin::new("https://localhost").unwrap().as_str(),
            "https://localhost"
        );
    }

    #[test]
    fn rejects_http_non_localhost() {
        assert!(matches!(
            Origin::new("http://example.com"),
            Err(OriginError::InvalidScheme)
        ));
    }

    #[test]
    fn rejects_invalid_url() {
        assert!(matches!(
            Origin::new("not a url"),
            Err(OriginError::Invalid(_))
        ));
    }

    #[test]
    fn display_trait() {
        assert_eq!(
            Origin::new("https://example.com").unwrap().to_string(),
            "https://example.com"
        );
    }
}
