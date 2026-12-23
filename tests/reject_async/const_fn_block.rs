use std::future::Future; use std::pin::Pin; async fn a() -> i32 { 1 } const fn f() { async { 1 }; } fn main() {}
