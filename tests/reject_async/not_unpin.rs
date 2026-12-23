use std::future::Future; use std::pin::Pin; async fn a() -> i32 { 1 } fn s<T: Unpin>(t: T) {} fn main() { s(a()); }
