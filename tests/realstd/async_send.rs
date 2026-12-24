// edition: 2024
// What a future gives need not be `Send`: at an `.await` it is not there yet.
use std::{future::*, pin::Pin};
trait A { type C; fn f() -> Pin<Box<dyn Future<Output = Self::C> + Send>>; }
struct X(*const u8);
impl A for u8 { type C = X; fn f() -> Pin<Box<dyn Future<Output = X> + Send>> { Box::pin(ready(()).map_()) } }
trait M { fn map_(self) -> impl Future<Output = X> + Send; }
impl M for Ready<()> { fn map_(self) -> impl Future<Output = X> + Send { async { self.await; X(&5u8) } } }
fn s<T: Send + Future>(x: T) -> Option<T::Output> { let mut x = Box::pin(x); match x.as_mut().poll(&mut std::task::Context::from_waker(std::task::Waker::noop())) { std::task::Poll::Ready(x) => Some(x), _ => None } }
fn t<T: A>() -> Pin<Box<dyn Future<Output = u8> + Send>> { Box::pin(async move { T::f().await; let _: T::C = T::f().await; 3 }) }
fn main() { println!("{:?} {:?}", s(t::<u8>()), s(async { let x = u8::f().await; unsafe { *x.0 } })); }
