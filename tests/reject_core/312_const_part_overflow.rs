// A constant within a const fn has a body of its own.
// flags: -O
const X: u8 = 200; const fn f() -> u8 { const B: u8 = X + 100; B }
fn main() { println!("{}", f()); }
