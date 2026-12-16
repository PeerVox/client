use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::{fmt, str::FromStr};
pub const EPOCH_MS: u64 = 1_704_067_200_000;
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct Snowflake(u64);
impl Snowflake {
    pub fn parse(s: &str) -> Result<Self, std::num::ParseIntError> {
        s.parse().map(Self)
    }
    pub fn as_u64(self) -> u64 {
        self.0
    }
    pub fn timestamp_ms(self) -> u64 {
        (self.0 >> 22) + EPOCH_MS
    }
}
impl fmt::Display for Snowflake {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        self.0.fmt(f)
    }
}
impl FromStr for Snowflake {
    type Err = std::num::ParseIntError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        Self::parse(s)
    }
}
impl Serialize for Snowflake {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&self.to_string())
    }
}
impl<'de> Deserialize<'de> for Snowflake {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn numeric_order() {
        assert!(Snowflake::parse("9").unwrap() < Snowflake::parse("10").unwrap())
    }
    #[test]
    fn wire_string_roundtrip() {
        let s = Snowflake::parse("42").unwrap();
        assert_eq!(serde_json::to_string(&s).unwrap(), "\"42\"");
        assert_eq!(serde_json::from_str::<Snowflake>("\"42\"").unwrap(), s)
    }
    #[test]
    fn timestamp() {
        assert_eq!(
            Snowflake::parse(&(1000u64 << 22).to_string())
                .unwrap()
                .timestamp_ms(),
            EPOCH_MS + 1000
        )
    }
}
