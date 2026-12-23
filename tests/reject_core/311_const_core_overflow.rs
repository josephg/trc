// What does as the program does in the library has the checks in a constant even without them.
// flags: -C overflow-checks=off
const A: u8 = 20u8.pow(3);
fn main() { println!("{A}"); }
