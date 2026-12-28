use lab::*; fn f<T>(_: impl Fn(T), _: &[u8], _: T) {}
fn main() { f(|x| { let _: &[u8] = &[1u8, 2, 3]; let _ = x; }, &[1u8], 1u8); show!("ok"); }
