use crate::{a::{inner::two as t, *}, c::from_a};
pub fn base() -> i64 { 100 }
pub fn all() -> i64 { t() + one() + from_a() + Thing { v: 1 }.v }
