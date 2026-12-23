trait H {} impl<F, Fut> H for F where Fut: Send, F: FnOnce() -> Fut {} fn need<X: H>(h: X) {} fn h() -> impl Sized { &1 as *const i32 } fn main() { need(h) }
