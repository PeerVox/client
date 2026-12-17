//! `Embed` (types.ts:540, `docs/systems/embeds.md`). Le serveur résout les liens après la
//! création du message (extraction des 5 premières URL, classification, métadonnées avec
//! protection SSRF) : il n'existe ni route `resolve`/`render` ni HTML rendu côté serveur. Les
//! embeds arrivent dans `message.embeds` et par `embeds_resolved` / `dm_embeds_resolved`.
use serde::Deserialize;

/// Tolérant : un embed mal formé ne doit jamais faire échouer le décodage d'un message.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EmbedWire {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub url: String,
    /// `generic | video | image | audio | rich` ; valeur inconnue traitée comme `generic`.
    #[serde(default)]
    pub embed_type: String,
    /// `youtube | vimeo | spotify`.
    #[serde(default)]
    pub provider: Option<String>,
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub description: Option<String>,
    /// Miniature ou `og:image`.
    #[serde(default)]
    pub image: Option<String>,
    /// URL de lecteur intégrable (iframe), calculée par le serveur.
    #[serde(default)]
    pub embed_url: Option<String>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parses_full_and_sparse_embeds() {
        let e: EmbedWire = serde_json::from_str(
            r#"{"id":"1","messageId":"5","dmMessageId":null,"url":"https://youtu.be/x","embedType":"video","provider":"youtube","title":"T","description":null,"image":"https://i/x.jpg","embedUrl":"https://www.youtube-nocookie.com/embed/x","width":480,"height":360,"color":null,"createdAt":1}"#,
        )
        .unwrap();
        assert_eq!(
            (e.provider.as_deref(), e.width, e.title.as_deref()),
            (Some("youtube"), Some(480), Some("T"))
        );
        let s: EmbedWire = serde_json::from_str(r#"{"url":"https://x"}"#).unwrap();
        assert_eq!((s.embed_type.as_str(), s.image), ("", None));
    }
}
