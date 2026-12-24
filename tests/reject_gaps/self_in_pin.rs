use std::pin::Pin; struct S; impl S { fn a(self: Pin<S>) {} } fn main() {}
