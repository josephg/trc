// `&CONST` is static by its value, not by its type.
use std::cell::Cell; const N: Option<Cell<i32>> = None; const E: &[Cell<i32>] = &[]; struct W(u8, Option<Cell<u8>>); const V: W = W(7, None);
fn f() -> &'static Option<Cell<i32>> { &N } fn g() -> &'static W { &V } fn main() { let (a, b) = (f(), g()); if !a.is_none() || b.0 != 7 || E.len() != 0 { panic!() } }
