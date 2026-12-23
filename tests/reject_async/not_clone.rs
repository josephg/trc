use std::future::Future; use std::pin::Pin; async fn a() -> i32 { 1 } fn s<T: Clone>(t: T) {} fn main() { s(a()); }
