use std::future::Future; use std::pin::Pin; async fn a() -> i32 { 1 } struct D; impl Drop for D { fn drop(&mut self) { a().await } } fn main() {}
