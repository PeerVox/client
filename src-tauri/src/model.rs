use bs_core::{Channel, Space};
use bs_protocol::{AttachmentWire, EmbedWire, MessageWithUser, User};
use serde::Serialize;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicUser {
    pub id: String,
    pub username: String,
    pub display_name: Option<String>,
    pub avatar: Option<String>,
    pub avatar_color: Option<String>,
    pub accent_color: Option<String>,
    pub status: String,
    pub custom_status: Option<String>,
    pub is_admin: bool,
}

impl From<&User> for PublicUser {
    fn from(user: &User) -> Self {
        Self {
            id: user.id.clone(),
            username: user.username.clone(),
            display_name: user.display_name.clone(),
            avatar: user.avatar.clone(),
            avatar_color: user.avatar_color.clone(),
            accent_color: user.accent_color.clone(),
            status: user.status.clone(),
            custom_status: user.custom_status.clone(),
            is_admin: user.is_admin,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicSpace {
    pub id: String,
    pub name: String,
    pub owner_id: String,
    pub created_at: i64,
}

impl From<Space> for PublicSpace {
    fn from(space: Space) -> Self {
        Self {
            id: space.id.to_string(),
            name: space.name,
            owner_id: space.owner_id.to_string(),
            created_at: space.created_at,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicChannel {
    pub id: String,
    pub space_id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub position: i32,
    pub my_permissions: Option<String>,
}

impl From<Channel> for PublicChannel {
    fn from(channel: Channel) -> Self {
        Self {
            id: channel.id.to_string(),
            space_id: channel.space_id.to_string(),
            name: channel.name,
            kind: match channel.kind {
                bs_core::ChannelKind::Text => "text",
                bs_core::ChannelKind::Voice => "voice",
            },
            position: channel.position,
            my_permissions: channel.permissions.map(|bits| bits.to_string()),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicAttachment {
    pub id: String,
    pub message_id: String,
    pub filename: String,
    pub original_name: String,
    pub mimetype: String,
    pub size: u64,
    pub thumbnail_filename: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
    pub duration: Option<f64>,
    pub playable: Option<bool>,
    pub created_at: i64,
}

impl From<&AttachmentWire> for PublicAttachment {
    fn from(attachment: &AttachmentWire) -> Self {
        Self {
            id: attachment.id.clone(),
            message_id: attachment.message_id.clone(),
            filename: attachment.filename.clone(),
            original_name: attachment.original_name.clone(),
            mimetype: attachment.mimetype.clone(),
            size: attachment.size,
            thumbnail_filename: attachment.thumbnail_filename.clone(),
            width: attachment.width,
            height: attachment.height,
            duration: attachment.duration,
            playable: attachment.playable,
            created_at: attachment.created_at,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicEmbed {
    pub id: String,
    pub url: String,
    pub embed_type: String,
    pub provider: Option<String>,
    pub title: Option<String>,
    pub description: Option<String>,
    pub image: Option<String>,
    pub embed_url: Option<String>,
    pub width: Option<u32>,
    pub height: Option<u32>,
}

impl From<&EmbedWire> for PublicEmbed {
    fn from(embed: &EmbedWire) -> Self {
        Self {
            id: embed.id.clone(),
            url: embed.url.clone(),
            embed_type: embed.embed_type.clone(),
            provider: embed.provider.clone(),
            title: embed.title.clone(),
            description: embed.description.clone(),
            image: embed.image.clone(),
            embed_url: embed.embed_url.clone(),
            width: embed.width,
            height: embed.height,
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PublicMessage {
    pub id: String,
    pub channel_id: String,
    pub user_id: String,
    pub content: Option<String>,
    pub created_at: i64,
    pub edited_at: Option<i64>,
    #[serde(rename = "type")]
    pub kind: Option<String>,
    pub user: Option<PublicUser>,
    pub attachments: Vec<PublicAttachment>,
    pub embeds: Vec<PublicEmbed>,
}

impl From<MessageWithUser> for PublicMessage {
    fn from(message: MessageWithUser) -> Self {
        Self {
            id: message.id,
            channel_id: message.channel_id,
            user_id: message.user_id,
            content: message.content,
            created_at: message.created_at,
            edited_at: message.edited_at,
            kind: message.kind,
            user: message.user.as_ref().map(PublicUser::from),
            attachments: message
                .attachments
                .iter()
                .map(PublicAttachment::from)
                .collect(),
            embeds: message.embeds.iter().map(PublicEmbed::from).collect(),
        }
    }
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AuthResult {
    pub origin: String,
    pub user: PublicUser,
}
