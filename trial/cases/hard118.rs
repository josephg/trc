use lab::*; fn f(c: bool) -> usize { let s = String::from("abc"); let x = if c { &s } else { "a" }; x.len() }
fn main() { show!(f(true), f(false)); }
