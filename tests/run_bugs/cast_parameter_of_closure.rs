// Neither the type of `v` nor that of the cast is known when the closure is read.
fn main() { let c = 300u64; let f = |v| v as _; let x: u8 = f(c); println!("{}", x); }
