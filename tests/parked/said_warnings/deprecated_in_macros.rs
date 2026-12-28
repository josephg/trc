// Constants and calls that a macro is given, and those in constants.
#![allow(dead_code)]
use std::{u8, u64, f64};
trait B { const M: u64; fn min() -> Self; }
macro_rules! imp { ($t:ty, $min:expr) => { impl B for $t { const M: u64 = 1; fn min() -> $t { $min } } } }
imp!(u8, u8::MIN);
imp!(u64, u64::max_value());
imp!(f64, core::f64::NAN);
macro_rules! own { ($t:ident) => { std::$t::MAX } }
macro_rules! two { ($t:ident) => { $t::max_value() } }
pub fn main() { let _ = (own!(i8), two!(i16), u8::MIN, u64::max_value(), std::f32::NAN); println!("{}", u8::max_value()); assert_eq!(i8::min_value(), -128); }
