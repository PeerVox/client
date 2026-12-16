use std::time::Duration;
pub fn next_delay(attempt: u32) -> Duration {
    Duration::from_secs(1u64.checked_shl(attempt.min(5)).unwrap_or(30).min(30))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn capped_exponential() {
        assert_eq!(next_delay(0), Duration::from_secs(1));
        assert_eq!(next_delay(2), Duration::from_secs(4));
        assert_eq!(next_delay(10), Duration::from_secs(30))
    }
}
