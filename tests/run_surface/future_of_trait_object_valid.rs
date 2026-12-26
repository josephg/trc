use std::future::Future; pub trait Rs: Send {} pub struct Ba<T>(pub T); pub trait Rd { fn open(&self) -> impl Future<Output = Box<dyn Rs>>; fn len<'a>(&self, x: &'a u8) -> impl Future<Output = &'a u8>; } impl<T> Rd for Ba<T> { async fn open(&self) -> Box<dyn Rs> { loop {} } async fn len<'a>(&self, x: &'a u8) -> &'a u8 { x } }
fn a() {} async fn aa(t: &Ba<u8>) -> Box<dyn Rs> { t.open().await }
fn b() {} async fn bb<'a, T>(t: &Ba<T>, x: &'a u8) -> &'a u8 { t.len(x).await }
fn main() {}
