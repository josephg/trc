const fn k(f: fn(u8) -> u8) -> u8 { f(1) }
fn main() { let n = 3; const { n + 1 }; println!("{}", k(|x| x)); }
