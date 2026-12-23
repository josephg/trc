struct Z<T>(T, i32);
const fn cg<T: Clone>(w: Z<T>) -> i32 { w.1 }
fn main() { println!("{}", cg(Z(1u8, 13))); }
