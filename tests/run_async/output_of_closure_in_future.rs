// hyper 0.14's client: what closures and futures within others give, asked for when all types are known: `G: FnOnce(F::Output) -> U`, `B: Future<Output = A::Output>`.
use std::{future::Future, pin::Pin, task::{Context, Poll}};
enum No {}
struct Rx<T>(Vec<T>); struct Next<S>(Option<S>); struct Map<F, G>(Option<(F, G)>);
impl<T> Rx<T> { fn next(self) -> Next<Self> { Next(Some(self)) } }
impl<T> Unpin for Rx<T> {} impl<S: Unpin> Unpin for Next<S> {} impl<F: Unpin, G> Unpin for Map<F, G> {}
trait St { type Item; } impl<T> St for Rx<T> { type Item = T; }
impl<S: St + Unpin> Future for Next<S> { type Output = (Option<S::Item>, S); fn poll(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Self::Output> { Poll::Ready((None, self.0.take().unwrap())) } }
trait Ext: Future { fn map<U, G: FnOnce(Self::Output) -> U>(self, g: G) -> Map<Self, G> where Self: Sized { Map(Some((self, g))) } }
impl<F: Future> Ext for F {}
impl<F: Future + Unpin, U, G: FnOnce(F::Output) -> U> Future for Map<F, G> { type Output = U; fn poll(mut self: Pin<&mut Self>, c: &mut Context<'_>) -> Poll<U> { let (mut f, g) = self.0.take().unwrap(); match Pin::new(&mut f).poll(c) { Poll::Ready(x) => Poll::Ready(g(x)), _ => Poll::Pending } } }
enum Either<A, B> { L(A), R(B) }
impl<A: Future, B: Future<Output = A::Output>> Future for Either<A, B> { type Output = A::Output; fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Self::Output> { todo!() } }
struct Select<A, B>(Option<(A, B)>);
impl<A: Future + Unpin, B: Future + Unpin> Future for Select<A, B> { type Output = Either<(A::Output, B), (B::Output, A)>; fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Self::Output> { todo!() } }
struct SendBuf<B>(Option<B>);
trait Body { type Data; }
struct Conn<T, B>(T, Option<SendBuf<B>>);
impl<T: Unpin, B> Future for Conn<T, B> { type Output = Result<(), u8>; fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Self::Output> { todo!() } }
struct Exec; impl Exec { fn execute<F>(&self, f: F) where F: Future<Output = ()> + Send + 'static {} }
async fn handshake<T, B>(io: T, exec: Exec, e: bool) where T: Send + Unpin + 'static, B: Body, B::Data: Send + Unpin + 'static {
    let mut conn: Conn<T, B::Data> = Conn(io, None);
    let rx = Rx::<No>(vec![]).next().map(|(item, _rx)| { if let Some(never) = item { match never {} } });
    let conn = if e { let c = std::future::poll_fn(move |cx| { Pin::new(&mut conn).poll(cx) }); Either::L(c) } else { Either::R(conn) };
    let conn = Ext::map(conn, |r| { });
    exec.execute(task(conn, rx, vec![1u8]));
}
async fn task<C, D>(conn: C, rx: D, tx: Vec<u8>) where C: Future + Unpin, D: Future<Output = ()> + Unpin {
    match Select(Some((conn, rx))).await { Either::L(_) => {} Either::R(((), conn)) => { drop(tx); let _ = conn.await; } }
}
// The same by a trait of its own, whose types name others in turn: futures' `MapErr`.
trait FnOnce1<A> { type Output; fn call1(self, a: A) -> Self::Output; }
impl<T: FnOnce(A) -> R, A, R> FnOnce1<A> for T { type Output = R; fn call1(self, a: A) -> R { self(a) } }
struct ErrFn<F>(F);
impl<F: FnOnce1<E>, T, E> FnOnce1<Result<T, E>> for ErrFn<F> { type Output = Result<T, F::Output>; fn call1(self, r: Result<T, E>) -> Self::Output { r.map_err(|e| self.0.call1(e)) } }
struct Map1<F, G>(Option<(F, G)>);
impl<F: Future + Unpin, G: FnOnce1<F::Output, Output = T>, T> Future for Map1<F, G> { type Output = T; fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<T> { todo!() } }
trait TryFuture: Future { type Ok; type Error; }
impl<F: ?Sized + Future<Output = Result<T, E>>, T, E> TryFuture for F { type Ok = T; type Error = E; }
struct IntoFuture<F>(F);
impl<F: TryFuture> Future for IntoFuture<F> { type Output = Result<F::Ok, F::Error>; fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Self::Output> { todo!() } }
struct MapErr<F, G>(Map1<IntoFuture<F>, ErrFn<G>>);
impl<F, G> Future for MapErr<F, G> where Map1<IntoFuture<F>, ErrFn<G>>: Future { type Output = <Map1<IntoFuture<F>, ErrFn<G>> as Future>::Output; fn poll(self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<Self::Output> { todo!() } }
impl<F: Unpin, G> Unpin for Map1<F, G> {} impl<F: Unpin, G> Unpin for MapErr<F, G> {}
async fn handshake1<T, B>(io: T, exec: Exec, e: bool) where T: Send + Unpin + 'static, B: Body, B::Data: Send + Unpin + 'static {
    let mut conn: Conn<T, B::Data> = Conn(io, None);
    let conn = if e { Either::L(std::future::poll_fn(move |cx| { Pin::new(&mut conn).poll(cx) })) } else { Either::R(conn) };
    exec.execute(task(MapErr(Map1(Some((IntoFuture(conn), ErrFn(|e| { println!("{e}"); }))))), std::future::ready(()), vec![1u8]));
}
fn main() { println!("built"); }
