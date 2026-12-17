//! `Attachment` (`packages/shared/src/types.ts:512-533`), renvoyé par la dernière requête
//! `PATCH` d'un téléversement tus (`routes/files.ts:357-385`) puis lié à un message.
use serde::Deserialize;

#[derive(Clone, Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AttachmentWire {
    /// Identifiant à passer dans `attachments` à l'envoi du message.
    pub id: String,
    /// Vide tant que le fichier n'est lié à aucun message.
    #[serde(default)]
    pub message_id: String,
    /// Nom sur disque (snowflake + extension) : sert à `GET /api/uploads/:filename`.
    pub filename: String,
    pub original_name: String,
    #[serde(default)]
    pub mimetype: String,
    #[serde(default)]
    pub size: u64,
    #[serde(default)]
    pub thumbnail_filename: Option<String>,
    #[serde(default)]
    pub width: Option<u32>,
    #[serde(default)]
    pub height: Option<u32>,
    #[serde(default)]
    pub duration: Option<f64>,
    #[serde(default)]
    pub playable: Option<bool>,
    #[serde(default)]
    pub created_at: i64,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_final_patch_body_and_message_attachment() {
        let a: AttachmentWire = serde_json::from_str(
            r#"{"id":"9","messageId":"","filename":"9.png","originalName":"a b.png","mimetype":"image/png","size":12,"createdAt":3}"#,
        )
        .unwrap();
        assert_eq!(
            (a.id.as_str(), a.size, a.message_id.as_str(), a.width),
            ("9", 12, "", None)
        );
        let v: AttachmentWire = serde_json::from_str(
            r#"{"id":"9","messageId":"5","filename":"9.mp4","originalName":"v.mp4","mimetype":"video/mp4","size":1,
                "thumbnailFilename":"9_thumb.webp","width":640,"height":360,"duration":1.5,"playable":null,"createdAt":3,
                "federationStatus":null}"#,
        )
        .unwrap();
        assert_eq!(
            (v.width, v.duration, v.playable),
            (Some(640), Some(1.5), None)
        );
    }
}
