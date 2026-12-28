use lab::*; fn call(f: impl Fn(u8) -> u8, n: impl Into<u64>) -> u64 { f(2) as u64 + n.into() }
fn main() { show!(call(|x| x * 3, 5u8)); }
