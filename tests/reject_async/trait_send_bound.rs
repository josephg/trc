trait T { async fn f(&self) -> i32; } fn send<X: Send>(x: X) {} fn g<X: T>(x: X) { send(x.f()); }
fn main() {}
