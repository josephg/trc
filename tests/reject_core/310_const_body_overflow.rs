// The body of a constant has the checks for overflow also where a const fn that it calls has none.
// flags: -C overflow-checks=off
const X: u8 = 200;
fn main() { println!("{}", [0u8; (X + 100) as usize].len()); }
