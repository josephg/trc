// -: let chains need edition 2024 where the `if` and where each `let` is written, not where the macro is called
//@ m.rs: ; --edition 2021
#[macro_export] macro_rules! a { (($($t:tt)*)) => { if $($t)* { 1 } else { 0 } } }
#[macro_export] macro_rules! b { ($a:expr, $b:expr) => { if let None = $a && let None = $b { 1 } else { 0 } } }
//@ main.rs: m; --edition 2024
fn f(a: Option<u8>, b: Option<u8>) -> u8 { if let Some(x) = a && let Some(y) = b { x + y } else { 0 } }
fn main() {
    let _ = f(None, None);
    let _ = m::a!((let None = Some(1)));
    let _ = m::a!((let Some(0) = None && let Some(0) = None)); //~
}
