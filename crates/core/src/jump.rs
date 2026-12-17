//! Saut vers un message (résultat de recherche, aperçu de réponse…).
use bs_protocol::Snowflake;

/// Cible d'un saut : le message et son canal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct JumpToMessage {
    pub message_id: Snowflake,
    pub channel_id: Snowflake,
}

/// `jump_to_message(message_id, channel_id)`.
pub fn jump_to_message(message_id: Snowflake, channel_id: Snowflake) -> JumpToMessage {
    JumpToMessage {
        message_id,
        channel_id,
    }
}

/// Position relative (0.0 = haut, 1.0 = bas) d'un élément dans une liste de `len` éléments,
/// pour `snap_to` d'une liste défilante.
pub fn relative_position(index: usize, len: usize) -> f32 {
    if len <= 1 {
        0.0
    } else {
        index.min(len - 1) as f32 / (len - 1) as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn relative_position_bounds() {
        assert_eq!(relative_position(0, 0), 0.0);
        assert_eq!(relative_position(0, 1), 0.0);
        assert_eq!(relative_position(0, 5), 0.0);
        assert_eq!(relative_position(2, 5), 0.5);
        assert_eq!(relative_position(4, 5), 1.0);
        assert_eq!(relative_position(9, 5), 1.0);
    }
    #[test]
    fn constructor_keeps_ids() {
        let (m, c) = (
            Snowflake::parse("5").unwrap(),
            Snowflake::parse("9").unwrap(),
        );
        let j = jump_to_message(m, c);
        assert_eq!((j.message_id, j.channel_id), (m, c));
    }
}
