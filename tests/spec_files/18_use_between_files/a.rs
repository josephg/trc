pub mod inner;
use super::b::base;
pub struct Thing { pub v: i64 }
impl Thing { pub fn twice(&self) -> i64 { self.v * 2 } }
pub fn one() -> i64 { base() + 1 }
