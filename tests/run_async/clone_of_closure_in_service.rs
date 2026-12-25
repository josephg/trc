// A closure within a type with parameters is `Clone` as what it captures: asked for by an impl that tells the body of an answer (hyper over tower's `MapRequest`).
use std::future::Future;
trait Body { type Data; const FIRST: Self::Data; }
struct Full;
impl Body for Full { type Data = u8; const FIRST: u8 = 7; }
struct Response<B>(B);
trait Service<R> { type Response; fn call(&self, r: R) -> Self::Response; }
trait HttpService<R> { type ResBody: Body; fn answer(&self, r: R) -> Response<Self::ResBody>; }
impl<T: Service<R, Response = Response<B>>, R, B: Body> HttpService<R> for T { type ResBody = B; fn answer(&self, r: R) -> Response<B> { self.call(r) } }
#[derive(Clone)]
struct Hyper<S>(S);
impl<S: Service<R> + Clone, R> Service<R> for Hyper<S> { type Response = S::Response; fn call(&self, r: R) -> S::Response { self.0.call(r) } }
#[derive(Clone)]
struct Map<S, F>(S, F);
impl<S: Service<Q>, F: Fn(R) -> Q, R, Q> Service<R> for Map<S, F> { type Response = S::Response; fn call(&self, r: R) -> S::Response { self.0.call((self.1)(r)) } }
struct Conn<H: HttpService<u8>> { service: H, first: Option<<H::ResBody as Body>::Data> }
impl<H: HttpService<u8>> Conn<H> {
    async fn run(&mut self) { self.service.answer(1); self.first = Some(<H::ResBody as Body>::FIRST); }
}
async fn closed() {}
fn spawn<F: Future<Output = u8> + Send + 'static>(f: F) -> u8 {
    sent(move || {
        let mut f = std::pin::pin!(f);
        let std::task::Poll::Ready(r) = f.as_mut().poll(&mut std::task::Context::from_waker(std::task::Waker::noop())) else { panic!() };
        r
    })
}
fn serve<S>(s: S) -> u8 where S: Service<u8, Response = Response<Full>> + Clone + Send + 'static {
    let n = 1; let h = Hyper(Map(s, move |r: u8| r + n));
    spawn(async move {
        let mut conn = Conn { service: h, first: None };
        closed().await;
        conn.run().await;
        conn.first.unwrap()
    })
}
#[derive(Clone)]
struct Own;
impl Service<u8> for Own { type Response = Response<Full>; fn call(&self, _: u8) -> Response<Full> { Response(Full) } }
// As `std::thread::spawn`, which wasm does not have.
fn sent<T: Send + 'static, F: FnOnce() -> T + Send + 'static>(f: F) -> T { f() }
fn main() { println!("{}", serve(Own)); }
