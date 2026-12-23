use std::future::Future; use std::pin::Pin; async fn a() -> i32 { 1 } async fn f(x: i32) { let y: u8 = a().await; } fn main() {}
