use std::future::Future; use std::pin::Pin; async fn a() -> i32 { 1 } fn f() { a().await; } fn main() {}
