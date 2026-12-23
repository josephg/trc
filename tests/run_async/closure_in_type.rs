// Is a future `Send` that holds a type with a closure of the same fn in it, whose fields are named by what that closure returns?
use std::future::*;
use std::task::{Context, Poll, Waker};
trait H { type O; fn o(&self) -> Self::O; }
struct C<F>(F);
impl<R: Default, F: Fn(u8) -> R> H for C<F> { type O = R; fn o(&self) -> R { (self.0)(1) } }
struct E<T: H>(T, Option<T::O>);
enum V<T: H> { A(T::O), #[allow(dead_code)] B(T, Box<V<T>>) }
fn e<T: H>(t: T) -> E<T> { let o = t.o(); E(t, Some(o)) }
fn run<F: Future>(f: F) -> F::Output { let mut f = std::pin::pin!(f); loop { if let Poll::Ready(x) = f.as_mut().poll(&mut Context::from_waker(Waker::noop())) { return x; } } }
fn sent<T: Send + Future>(t: T) -> T::Output { run(t) }
// An impl that says less than its trait: what it calls is `Send` by the trait.
trait Call { fn call(&self) -> impl Future<Output = u32> + Send; }
struct Wrap<T>(T);
#[allow(refining_impl_trait)] impl<S: Call + Send> Call for Wrap<S> { fn call(&self) -> impl Future<Output = u32> { self.0.call() } }
struct Imp<T>(T);
#[allow(refining_impl_trait)] impl<T: Send + 'static> Call for Imp<T> { fn call(&self) -> impl Future<Output = u32> { async { 3 } } }
fn main() {
    println!("{}", sent(async { let i = e(C(|x: u8| x + 1)); ready(()).await; i.1.unwrap() }));
    println!("{}", sent(async { let v = V::<C<_>>::A(5u8); let c = C(|x: u8| x); let v = if c.o() == 9 { V::B(c, Box::new(v)) } else { v }; ready(()).await; match v { V::A(x) => x, V::B(..) => 0 } }));
    println!("{}", sent(async { let a = [1u8, 2]; let mut i = a.iter(); ready(()).await; i.next().map(|x| *x) }).unwrap());
    println!("{}", sent(Wrap(Imp("a")).call()));
}
