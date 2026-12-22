trait G1<T> {}
fn f(x: impl G1<fn() -> &u8>) {} fn main() {}
