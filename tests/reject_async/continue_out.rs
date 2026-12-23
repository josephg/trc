use std::future::Future; use std::pin::Pin; async fn a() -> i32 { 1 } fn main() { 'a: loop { let x = async { continue 'a; }; } }
