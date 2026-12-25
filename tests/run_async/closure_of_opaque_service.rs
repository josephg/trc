// A closure that returns an `impl Trait`: that `Conn` of it has its traits is known only when that type is, and the borrow checker asks earlier.
use std::{convert::Infallible, future::Future, marker::PhantomData, pin::Pin, task::{Context, Poll}};
trait Service<R> { type Response; type Error; type Future: Future<Output = Result<Self::Response, Self::Error>>; fn call(&self, r: R) -> Self::Future; }
struct ServiceFn<F, R> { f: F, _r: PhantomData<fn(R)> }
fn service_fn<F, R, S>(f: F) -> ServiceFn<F, R> where F: Fn(Vec<R>) -> S, S: Future { ServiceFn { f, _r: PhantomData } }
impl<F, B, Ret, ResB, E> Service<Vec<B>> for ServiceFn<F, B> where F: Fn(Vec<B>) -> Ret, Ret: Future<Output = Result<Option<ResB>, E>> {
    type Response = Option<ResB>; type Error = E; type Future = Ret;
    fn call(&self, r: Vec<B>) -> Ret { (self.f)(r) }
}
trait HttpService<B> { type ResBody; type Error; type Future: Future<Output = Result<Option<Self::ResBody>, Self::Error>>; fn go(&mut self, r: Vec<B>) -> Self::Future; }
impl<T, B1, B2> HttpService<B1> for T where T: Service<Vec<B1>, Response = Option<B2>> {
    type ResBody = B2; type Error = T::Error; type Future = T::Future;
    fn go(&mut self, r: Vec<B1>) -> Self::Future { self.call(r) }
}
struct Conn<S: HttpService<u8>> { s: S, fut: Option<S::Future>, body: Option<S::ResBody> }
impl<S: HttpService<u8>> Future for Conn<S> { type Output = Result<(), S::Error>; fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Self::Output> { Poll::Ready(Ok(())) } }
fn serve<S: HttpService<u8>>(s: S) -> Conn<S> { Conn { s, fut: None, body: None } }
async fn handle(d: String, r: Vec<u8>) -> Result<Option<String>, Infallible> { Ok(Some(format!("{d}{}", r.len()))) }
fn spawn<F: Future + Send + 'static>(f: F) where F::Output: Send + 'static { let mut f = Box::pin(f); let _ = f.as_mut().poll(&mut Context::from_waker(std::task::Waker::noop())); }
fn main() {
    let db = String::from("x");
    spawn(async move { let _ = serve(service_fn(move |r| handle(db.clone(), r))).await; });
    println!("done");
}
