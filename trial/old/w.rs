fn f(b: bool) -> u8 { if b { 3 } else { while b {} 4 } }
fn main() { println!("{} {}", f(true), f(false)); }
