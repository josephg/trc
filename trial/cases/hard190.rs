use lab::*; fn f(n: u8) -> String { if n == 0 { String::from("z") } else { panic!("x") } }
fn g() -> u8 { let x = f(0); let y: usize = match x.len() { 1 => return 5, n => n }; y as u8 }
fn main() { show!(g()); }
