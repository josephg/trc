#[derive(Debug)] struct A(u8);
fn f<T: std::fmt::Debug>(_: T) {}
struct N;
fn main() { f(A(1)); f(N); }
