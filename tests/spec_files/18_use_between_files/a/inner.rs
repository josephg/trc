use super::one;
pub fn two() -> i64 { one() + self::three() }
fn three() -> i64 { crate::b::base() / 10 }
