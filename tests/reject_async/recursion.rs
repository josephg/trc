use std::future::Future; use std::pin::Pin; async fn a() -> i32 { 1 } async fn f() -> i32 { f().await } fn main() {}
