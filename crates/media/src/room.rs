use bs_protocol::{LiveKitTarget, Snowflake};

/// Room d'un salon vocal d'espace : le serveur nomme la room par l'ID du salon.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VoiceRoom {
    pub channel_id: Snowflake,
    pub room_name: String,
}
impl VoiceRoom {
    pub fn new(channel_id: Snowflake) -> Self {
        Self {
            channel_id,
            room_name: channel_id.to_string(),
        }
    }
    pub fn target(&self) -> LiveKitTarget {
        LiveKitTarget::ChannelId(self.channel_id.to_string())
    }
}

/// Room d'un appel DM : `federatedId` du DM s'il existe, sinon `dm-{id}` (livekit.ts).
/// Indicatif : le nom faisant foi est celui du jeton émis par le serveur.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DmCallRoom {
    pub dm_id: Snowflake,
    pub room_name: String,
}
impl DmCallRoom {
    pub fn new(dm_id: Snowflake, federated_id: Option<&str>) -> Self {
        Self {
            dm_id,
            room_name: match federated_id {
                Some(f) if !f.is_empty() => f.to_owned(),
                _ => format!("dm-{dm_id}"),
            },
        }
    }
    pub fn target(&self) -> LiveKitTarget {
        LiveKitTarget::DmChannelId(self.dm_id.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn room_names() {
        let id = Snowflake::parse("42").unwrap();
        assert_eq!(VoiceRoom::new(id).room_name, "42");
        assert_eq!(DmCallRoom::new(id, None).room_name, "dm-42");
        assert_eq!(DmCallRoom::new(id, Some("")).room_name, "dm-42");
        assert_eq!(DmCallRoom::new(id, Some("fed-1")).room_name, "fed-1");
    }
    #[test]
    fn targets() {
        let id = Snowflake::parse("42").unwrap();
        assert_eq!(
            VoiceRoom::new(id).target(),
            LiveKitTarget::ChannelId("42".into())
        );
        assert_eq!(
            DmCallRoom::new(id, None).target(),
            LiveKitTarget::DmChannelId("42".into())
        );
    }
}
