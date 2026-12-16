use anyhow::{Context, Result};
use bs_core::Origin;

pub struct Config {
    pub origin: Origin,
}

impl Config {
    pub fn from_instance(instance: &str) -> Result<Self> {
        let origin = Origin::new(instance).context("URL d'instance invalide")?;
        Ok(Config { origin })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_instance() {
        let config = Config::from_instance("https://example.com/").unwrap();
        assert_eq!(config.origin.as_str(), "https://example.com");
    }

    #[test]
    fn rejects_invalid_url() {
        let result = Config::from_instance("not a url");
        assert!(result.is_err());
    }

    #[test]
    fn localhost_allowed() {
        let config = Config::from_instance("http://localhost:8080").unwrap();
        assert_eq!(config.origin.as_str(), "http://localhost:8080");
    }
}
