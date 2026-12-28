use lab::*; fn call<R>(f: impl Fn() -> R) -> R { f() }
fn main() { let r: &[u8] = call::<&[u8]>(|| &[1, 2, 3]); show!(r.len()); }
