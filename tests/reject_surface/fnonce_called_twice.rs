fn w<F: FnOnce(u8) -> u8>(f: F) -> F { f } fn main() { let mut x = 0; let mut c = w(|n| { x += 1; n }); println!("{}", c(1)); println!("{}", c(1)); }
