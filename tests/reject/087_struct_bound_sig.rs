trait B {}
struct W<T: B>(T);
fn f(x: W<u8>) {}
fn main() {}
