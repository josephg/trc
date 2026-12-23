use std::future::Future; use std::pin::Pin; async fn a() -> i32 { 1 } async fn f() { 5i32.await; } fn main() {}
