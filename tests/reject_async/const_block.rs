use std::future::Future; use std::pin::Pin; async fn a() -> i32 { 1 } const X: i32 = async { 1 }; fn main() {}
