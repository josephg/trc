fn main() { let a = [0u8; { const fn g(x: usize) -> usize { x * 2 } g(3) }]; println!("{}", a.len()); }
