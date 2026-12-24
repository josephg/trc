// `impl Trait` within `dyn Trait<Item = ..>` in the result of a trait's fn.
use std::future::Future; use std::pin::Pin;
trait T { type Error; fn m<'a>(&'a self) -> Pin<Box<dyn Future<Output = Result<impl AsRef<str> + Send + Sync, Self::Error>> + Send + 'a>>; }
struct S;
impl T for S { type Error = (); fn m<'a>(&'a self) -> Pin<Box<dyn Future<Output = Result<impl AsRef<str> + Send + Sync, Self::Error>> + Send + 'a>> { Box::pin(async move { Ok("Hello") }) } }
fn main() { let s: &'static S = &S; let mut f = s.m(); let w = std::task::Waker::noop(); let mut c = std::task::Context::from_waker(w); match f.as_mut().poll(&mut c) { std::task::Poll::Ready(Ok(x)) => println!("{}", x.as_ref()), _ => {} } }
