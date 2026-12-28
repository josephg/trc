use lab::*; fn f(n: u8) -> &'static [u8] { if n == 0 { &[1, 2] } else { &[3] } }
fn g() -> &'static (u8, &'static str) { &(1, "x") }
fn main() { let a = f(0); let b = f(1); show!(a.len(), b[0], g().1); }
