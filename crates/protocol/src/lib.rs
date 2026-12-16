use serde::{Deserialize, Serialize};
use std::{fmt, str::FromStr};

#[derive(Clone, PartialEq, Eq)]
pub struct Secret<T>(T);
impl<T> Secret<T> { pub fn new(value: T) -> Self { Self(value) } pub fn expose(&self) -> &T { &self.0 } }
impl<T> fmt::Debug for Secret<T> { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("Secret([REDACTED])") } }

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub struct Snowflake(u64);
impl Snowflake { pub fn parse(s: &str) -> Result<Self, std::num::ParseIntError> { s.parse().map(Self) } pub fn as_u64(self)->u64 { self.0 } }
impl FromStr for Snowflake { type Err=std::num::ParseIntError; fn from_str(s:&str)->Result<Self,Self::Err>{Self::parse(s)} }
impl fmt::Display for Snowflake { fn fmt(&self,f:&mut fmt::Formatter<'_>)->fmt::Result{self.0.fmt(f)} }

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag="type", rename_all="snake_case")]
pub enum ClientEvent { Auth { token:String, client:Option<String> }, Ping }
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag="type", rename_all="snake_case")]
pub enum ServerEvent { Pong, Error { message:String, #[serde(default)] code:Option<String> }, Unknown }
