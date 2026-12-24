struct A<T, V = [T]>(T, V);
fn f(_: &A<u8>) {}
fn main() {}
