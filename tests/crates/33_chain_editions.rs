// Let chains of a macro written in 2024 also work in a crate of 2021.
//@ m.rs: ; --edition 2024
#[macro_export] macro_rules! b { ($a:expr, $b:expr) => { if let Some(x) = $a && let Some(y) = $b { x + y } else { 0 } } }
#[macro_export] macro_rules! w { ($a:expr) => { { let mut a = $a; let mut n = 0; while let Some(x) = a && x > 0 { a = Some(x - 1); n += x; } n } } }
//@ main.rs: m io; --edition 2021
fn main() { io::n(m::b!(Some(1), Some(2))); io::n(m::b!(Some(1), None::<i64>)); io::n(m::w!(Some(4))); }
//@ expected
3
0
10
