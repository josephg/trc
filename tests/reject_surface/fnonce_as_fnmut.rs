fn w<F: FnOnce(u8) -> u8>(f: F) -> F { f } fn m<F: FnMut(u8) -> u8>(f: F) -> F { f } fn main() { let mut x = 0; let c = w(|n| { x += 1; n }); m(c); }
