//! Embeds de messages : modèle client et vue (le « rendu » : l'UI native n'a pas de HTML ; le
//! serveur n'en fournit pas). Les URL venant d'un message sont des données non fiables : seules
//! `http`/`https` avec un hôte sont conservées (jamais `javascript:`, `data:`, `file:`…).
use bs_protocol::EmbedWire;
use url::Url;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EmbedKind {
    Generic,
    Video,
    Image,
    Audio,
    Rich,
}
impl EmbedKind {
    fn parse(s: &str) -> Self {
        match s {
            "video" => Self::Video,
            "image" => Self::Image,
            "audio" => Self::Audio,
            "rich" => Self::Rich,
            _ => Self::Generic, // « generic » et types futurs
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Embed {
    pub url: String,
    pub kind: EmbedKind,
    pub provider: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub image: Option<String>,
    /// Lecteur intégrable (iframe) calculé par le serveur.
    pub embed_url: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

/// URL `http(s)` avec hôte, sinon `None`.
pub fn safe_http_url(s: &str) -> Option<String> {
    let u = Url::parse(s.trim()).ok()?;
    (matches!(u.scheme(), "http" | "https") && u.host_str().is_some()).then(|| u.to_string())
}

fn text(s: &Option<String>) -> Option<String> {
    s.as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_owned)
}

/// `None` si l'URL du lien est inutilisable ; une image ou un lecteur dangereux est retiré.
pub fn embed_from_wire(w: &EmbedWire) -> Option<Embed> {
    Some(Embed {
        url: safe_http_url(&w.url)?,
        kind: EmbedKind::parse(&w.embed_type),
        provider: text(&w.provider),
        title: text(&w.title),
        description: text(&w.description),
        image: w.image.as_deref().and_then(safe_http_url),
        embed_url: w.embed_url.as_deref().and_then(safe_http_url),
        width: w.width,
        height: w.height,
    })
}

/// Embeds valides d'une liste (les invalides sont ignorés).
pub fn embeds_from_wire(ws: &[EmbedWire]) -> Vec<Embed> {
    ws.iter().filter_map(embed_from_wire).collect()
}

/// Ce que l'interface doit afficher pour un embed.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum EmbedView {
    /// Image directe (lien vers un fichier image).
    Image {
        url: String,
        width: Option<u32>,
        height: Option<u32>,
    },
    Audio {
        url: String,
    },
    /// Vidéo : lecteur du fournisseur (`player`) ou fichier vidéo direct (`url`).
    Video {
        url: String,
        player: Option<String>,
        title: Option<String>,
        thumbnail: Option<String>,
    },
    /// Contenu riche intégrable (Spotify).
    Rich {
        player: Option<String>,
        url: String,
        title: Option<String>,
    },
    /// Carte d'aperçu de lien.
    Card {
        url: String,
        title: Option<String>,
        description: Option<String>,
        thumbnail: Option<String>,
    },
}

pub fn embed_view(e: &Embed) -> EmbedView {
    match e.kind {
        EmbedKind::Image => EmbedView::Image {
            url: e.url.clone(),
            width: e.width,
            height: e.height,
        },
        EmbedKind::Audio => EmbedView::Audio { url: e.url.clone() },
        EmbedKind::Video => EmbedView::Video {
            url: e.url.clone(),
            player: e.embed_url.clone(),
            title: e.title.clone(),
            thumbnail: e.image.clone(),
        },
        EmbedKind::Rich => EmbedView::Rich {
            player: e.embed_url.clone(),
            url: e.url.clone(),
            title: e.title.clone(),
        },
        EmbedKind::Generic => EmbedView::Card {
            url: e.url.clone(),
            title: e.title.clone(),
            description: e.description.clone(),
            thumbnail: e.image.clone(),
        },
    }
}

impl EmbedView {
    /// Ligne de texte pour une interface sans médias intégrés.
    pub fn summary(&self) -> String {
        match self {
            Self::Image { url, .. } => format!("🖼 {url}"),
            Self::Audio { url } => format!("🔊 {url}"),
            Self::Video { url, title, .. } => {
                format!("▶ {} — {url}", title.as_deref().unwrap_or("Vidéo"))
            }
            Self::Rich { url, title, .. } => {
                format!("♫ {} — {url}", title.as_deref().unwrap_or("Contenu"))
            }
            Self::Card {
                url,
                title,
                description,
                ..
            } => match (title, description) {
                (Some(t), Some(d)) => format!("🔗 {t} — {d} ({url})"),
                (Some(t), None) => format!("🔗 {t} ({url})"),
                (None, Some(d)) => format!("🔗 {d} ({url})"),
                (None, None) => format!("🔗 {url}"),
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn w(j: serde_json::Value) -> EmbedWire {
        serde_json::from_value(j).unwrap()
    }
    #[test]
    fn safe_urls_only_http_https_with_host() {
        assert!(safe_http_url("https://example.org/a?b=1").is_some());
        assert!(safe_http_url("http://example.org").is_some());
        for bad in [
            "javascript:alert(1)",
            "data:text/html,x",
            "file:///etc/passwd",
            "ftp://x.org",
            "https://",
            "pas une url",
            "",
        ] {
            assert!(safe_http_url(bad).is_none(), "{bad}");
        }
    }
    #[test]
    fn unsafe_link_drops_embed_unsafe_media_is_stripped() {
        assert!(embed_from_wire(&w(serde_json::json!({"url":"javascript:x"}))).is_none());
        let e = embed_from_wire(&w(serde_json::json!({"url":"https://x.org","image":"javascript:x","embedUrl":"data:x","title":"  "}))).unwrap();
        assert_eq!((e.image, e.embed_url, e.title), (None, None, None));
    }
    #[test]
    fn unknown_type_is_generic_and_invalid_are_skipped() {
        let v = embeds_from_wire(&[
            w(serde_json::json!({"url":"https://a.org","embedType":"hologram"})),
            w(serde_json::json!({"url":"nope"})),
        ]);
        assert_eq!(v.len(), 1);
        assert_eq!(v[0].kind, EmbedKind::Generic);
    }
    #[test]
    fn views_by_kind() {
        let mk = |t: &str, extra: serde_json::Value| {
            let mut j = serde_json::json!({"url":"https://x.org/f","embedType":t,"title":"T"});
            j.as_object_mut()
                .unwrap()
                .extend(extra.as_object().unwrap().clone());
            embed_view(&embed_from_wire(&w(j)).unwrap())
        };
        assert!(matches!(
            mk("image", serde_json::json!({"width":10,"height":20})),
            EmbedView::Image {
                width: Some(10),
                height: Some(20),
                ..
            }
        ));
        assert!(matches!(
            mk("audio", serde_json::json!({})),
            EmbedView::Audio { .. }
        ));
        assert!(
            matches!(mk("video", serde_json::json!({"embedUrl":"https://www.youtube-nocookie.com/embed/x","image":"https://i.org/t.jpg"})),
            EmbedView::Video { player: Some(p), thumbnail: Some(_), .. } if p.contains("youtube-nocookie"))
        );
        assert!(matches!(
            mk(
                "rich",
                serde_json::json!({"embedUrl":"https://open.spotify.com/embed/track/1"})
            ),
            EmbedView::Rich {
                player: Some(_),
                ..
            }
        ));
        assert!(matches!(
            mk("generic", serde_json::json!({"description":"D"})),
            EmbedView::Card {
                description: Some(_),
                ..
            }
        ));
    }
    #[test]
    fn summaries() {
        let card = |t: Option<&str>, d: Option<&str>| EmbedView::Card {
            url: "https://x.org/".into(),
            title: t.map(Into::into),
            description: d.map(Into::into),
            thumbnail: None,
        };
        assert_eq!(
            card(Some("T"), Some("D")).summary(),
            "🔗 T — D (https://x.org/)"
        );
        assert_eq!(card(Some("T"), None).summary(), "🔗 T (https://x.org/)");
        assert_eq!(card(None, None).summary(), "🔗 https://x.org/");
        assert_eq!(
            EmbedView::Video {
                url: "u".into(),
                player: None,
                title: None,
                thumbnail: None
            }
            .summary(),
            "▶ Vidéo — u"
        );
    }
}
