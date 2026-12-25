// `Send` of a struct whose fields name associated types that only a blanket impl gives, with what bounds say of others: `AndThenFuture` of warp and
// `Connection` of hyper-util.
use std::marker::PhantomData;
trait Give { type Output; fn give(self) -> Self::Output; }
trait TryGive: Give { type Ok; type Error; }
impl<F: Give<Output = Result<T, E>>, T, E> TryGive for F { type Ok = T; type Error = E; }
trait Func<A> { type Output; }
trait Combine<E>: Send + Sized { type One: Send; }
trait Base { type Extract; type Error; type Future: Give<Output = Result<Self::Extract, Self::Error>> + Send; fn filter(&self) -> Self::Future; }
trait Filter: Base {}
impl<T: Base> Filter for T {}
enum State<T: TryGive, F: Func<T::Ok>> where F::Output: TryGive + Send, <F::Output as TryGive>::Error: Combine<T::Error> { First(T, F), Second(F::Output) }
struct AndThen<T: Filter, F: Func<T::Extract>> where F::Output: TryGive + Send, <F::Output as TryGive>::Error: Combine<T::Error> { state: State<T::Future, F> }
fn sent<T: Send>(t: T) -> T { t }
fn first<T: Filter, F: Func<T::Extract> + Clone + Send>(x: AndThen<T, F>) -> T::Future where F::Output: TryGive + Send, <F::Output as TryGive>::Error: Combine<T::Error> {
    match sent(x).state { State::First(t, _) => t, State::Second(_) => panic!() }
}
struct Byte(u8);
impl Give for Byte { type Output = Result<u8, i8>; fn give(self) -> Result<u8, i8> { Ok(self.0) } }
struct Two;
impl Base for Two { type Extract = u8; type Error = i8; type Future = Byte; fn filter(&self) -> Byte { Byte(2) } }
#[derive(Clone)]
struct Same;
impl Func<u8> for Same { type Output = Byte; }
impl Combine<i8> for i8 { type One = i8; }

struct Response<B>(B);
struct Request;
trait Body { type Data; fn data(&self) -> Self::Data; }
trait Service<R> { type Response; type Future; }
trait Http<R> { type ResBody: Body; type Future; }
impl<T: Service<R, Response = Response<B>>, B: Body, R> Http<R> for T { type ResBody = B; type Future = T::Future; }
struct Dispatch<S: Http<Request>, B: Body>(Option<S::Future>, Option<B::Data>, PhantomData<S::ResBody>);
struct Connection<'a, S: Http<Request>, E> { dispatch: Dispatch<S, S::ResBody>, exec: &'a E }
fn serve<S: Service<Request, Response = Response<B>> + Send, B: Body + Send, E: Sync>(_: S, b: &B, exec: &E) -> bool where B::Data: Send, S::Future: Send {
    let c: Connection<S, E> = Connection { dispatch: Dispatch(None, Some(b.data()), PhantomData), exec };
    let c = sent(c);
    let _ = c.exec;
    c.dispatch.1.is_some() && c.dispatch.0.is_none()
}
struct Text;
impl Body for Text { type Data = u8; fn data(&self) -> u8 { 1 } }
struct Echo;
impl Service<Request> for Echo { type Response = Response<Text>; type Future = Byte; }
fn main() {
    println!("{:?} {}", first::<Two, Same>(AndThen { state: State::First(Two.filter(), Same) }).give(), serve(Echo, &Text, &3));
}
