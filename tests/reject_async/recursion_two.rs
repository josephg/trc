use std::future::Future; use std::pin::Pin; async fn a() -> i32 { 1 } async fn f(n: i32) -> i32 { if n > 0 { g(n - 1).await } else { 0 } } async fn g(n: i32) -> i32 { f(n).await } fn main() {}
