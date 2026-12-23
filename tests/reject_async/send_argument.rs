use std::future::Future; use std::pin::Pin; async fn a() -> i32 { 1 } fn s<T: Send>(t: T) {} async fn f(p: *const u8) { a().await; } fn main() { s(f(std::ptr::null())); }
