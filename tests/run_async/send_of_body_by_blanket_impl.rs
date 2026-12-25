// The body of an answer is told by a blanket impl, whose bound asks an impl, whose type a bound in scope tells (hyper's `HttpService` over `TowerToHyperService`).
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
impl<S: Service<R>, R> Service<R> for Hyper<S> { type Response = S::Response; fn call(&self, r: R) -> S::Response { self.0.call(r) } }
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
    spawn(async move {
        let mut conn = Conn { service: Hyper(s), first: None };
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
