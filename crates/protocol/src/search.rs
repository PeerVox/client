//! DTO de recherche. Sources : `packages/server/src/routes/search.ts` et `docs/systems/search.md`
//! (routes réelles : `/api/channels/:id/search`, `/api/dm/:id/search`, `…/messages/around`).
use crate::{chat::MessageWithUser, dm::DmMessageWire};
use serde::Deserialize;

/// Filtre `has`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HasFilter {
    File,
    Image,
    /// Attention : le serveur upstream calcule sa clause WHERE avant d'ajouter ce filtre ;
    /// `has=link` est donc sans effet côté serveur (`search.ts`, constaté à la lecture).
    Link,
}
impl HasFilter {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::File => "file",
            Self::Image => "image",
            Self::Link => "link",
        }
    }
}

/// Paramètres de recherche. `before`/`after` : dates ISO 8601 (une date invalide est ignorée
/// par le serveur). `from` : pseudo exact. Serveur : `limit` 1–50 (défaut 25), `offset` ≥ 0.
#[derive(Clone, Debug, Default)]
pub struct SearchFilters {
    pub q: Option<String>,
    pub from: Option<String>,
    pub has: Option<HasFilter>,
    pub before: Option<String>,
    pub after: Option<String>,
    pub offset: Option<u32>,
    pub limit: Option<u32>,
}
impl SearchFilters {
    pub fn text(q: impl Into<String>) -> Self {
        Self {
            q: Some(q.into()),
            ..Self::default()
        }
    }
    /// Paires `(clé, valeur)` à envoyer ; les valeurs vides (après trim) sont omises.
    pub fn pairs(&self) -> Vec<(&'static str, String)> {
        let mut v = Vec::new();
        let mut text = |k, s: &Option<String>| {
            if let Some(s) = s.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                v.push((k, s.to_owned()));
            }
        };
        text("q", &self.q);
        text("from", &self.from);
        text("before", &self.before);
        text("after", &self.after);
        if let Some(h) = self.has {
            v.push(("has", h.as_str().to_owned()));
        }
        if let Some(o) = self.offset {
            v.push(("offset", o.to_string()));
        }
        if let Some(l) = self.limit {
            v.push(("limit", l.to_string()));
        }
        v
    }
}

/// `{ results, totalCount }`, du plus récent au plus ancien.
#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchResponse<T> {
    pub results: Vec<T>,
    #[serde(default)]
    pub total_count: u32,
}
pub type ChannelSearchResponse = SearchResponse<MessageWithUser>;
pub type DmSearchResponse = SearchResponse<DmMessageWire>;

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn pairs_skip_blank_and_keep_order() {
        let f = SearchFilters {
            q: Some("  salut ".into()),
            from: Some("   ".into()),
            has: Some(HasFilter::Image),
            before: Some("2026-01-01".into()),
            offset: Some(25),
            limit: Some(10),
            ..Default::default()
        };
        assert_eq!(
            f.pairs(),
            [
                ("q", "salut".to_string()),
                ("before", "2026-01-01".into()),
                ("has", "image".into()),
                ("offset", "25".into()),
                ("limit", "10".into())
            ]
        );
        assert!(SearchFilters::default().pairs().is_empty());
    }
    #[test]
    fn response_parses() {
        let r: ChannelSearchResponse = serde_json::from_str(
            r#"{"results":[{"id":"5","channelId":"10","userId":"7","content":"a"}],"totalCount":42}"#,
        )
        .unwrap();
        assert_eq!((r.results.len(), r.total_count), (1, 42));
    }
}
