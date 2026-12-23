use std::future::Future; use std::pin::Pin; async fn a() -> i32 { 1 } fn main() { let x = async { let c = || a().await; }; }
