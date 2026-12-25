// More shapes in which a closure returns an `impl Trait` and a struct of others projects through it.
use std::{convert::Infallible, future::Future, marker::PhantomData, pin::Pin, task::{Context, Poll}, collections::HashMap};
fn go<F: Future>(f: F) -> F::Output { let mut f = Box::pin(f); loop { if let Poll::Ready(x) = f.as_mut().poll(&mut Context::from_waker(std::task::Waker::noop())) { return x; } } }
fn evens(n: u32) -> impl Iterator<Item = u32> + Clone { (0..n).filter(|x| x % 2 == 0) }
async fn say(s: &str, n: u32) -> Result<String, Infallible> { Ok(format!("{s}{n}")) }
trait Step<A> { type Out; type Fut: Future<Output = Self::Out>; fn step(&self, a: A) -> Self::Fut; }
impl<A, F: Fn(A) -> R, R: Future<Output = Result<T, E>>, T, E> Step<A> for F { type Out = Result<T, E>; type Fut = R; fn step(&self, a: A) -> R { self(a) } }
struct Then<A, S: Step<A>, G> { s: S, g: G, last: Option<S::Out>, _a: PhantomData<fn(A)> }
impl<A, S: Step<A>, G: Fn(&S::Out) -> usize> Then<A, S, G> { fn new(s: S, g: G) -> Self { Then { s, g, last: None, _a: PhantomData } } async fn run(&mut self, a: A) -> usize { let o = self.s.step(a).await; let n = (self.g)(&o); self.last = Some(o); n } }
struct Flat<I: Iterator, U: IntoIterator, F: Fn(I::Item) -> U> { i: I, f: F, cur: Option<U::IntoIter> }
impl<I: Iterator, U: IntoIterator, F: Fn(I::Item) -> U> Iterator for Flat<I, U, F> { type Item = U::Item; fn next(&mut self) -> Option<U::Item> { loop { if let Some(c) = &mut self.cur { if let Some(x) = c.next() { return Some(x); } } self.cur = Some((self.f)(self.i.next()?).into_iter()); } } }
struct Lazy<K, F: Fn(&K) -> R, R: Future> where R::Output: Clone { m: HashMap<String, R::Output>, f: F, _k: PhantomData<K> }
impl<K: ToString, F: Fn(&K) -> R, R: Future> Lazy<K, F, R> where R::Output: Clone { async fn get(&mut self, k: K) -> R::Output { if let Some(x) = self.m.get(&k.to_string()) { return x.clone(); } let v = (self.f)(&k).await; self.m.insert(k.to_string(), v.clone()); v } }
fn wrap<S: Step<u32>>(s: S) -> Then<u32, S, impl Fn(&S::Out) -> usize> { Then::new(s, |_| 7) }
fn main() {
    let base = String::from("b");
    let b = &base;
    let mut t = Then::new(move |n: u32| say(b, n), |r: &Result<String, Infallible>| r.as_ref().map_or(0, |s| s.len()));
    println!("{} {:?}", go(t.run(12)), t.last);
    let mut w = wrap(|n: u32| async move { if n > 3 { Err(n) } else { Ok("x") } });
    println!("{} {:?}", go(w.run(4)), w.last);
    drop(w);
    println!("{:?}", Flat { i: evens(9), f: |n| evens(n), cur: None }.map(|x| x + 1).collect::<Vec<_>>());
    println!("{:?}", evens(5).flat_map(|n| evens(n).zip(evens(n + 1))).peekable().peek());
    let mut l = Lazy { m: HashMap::new(), f: |k: &u32| { let k = *k; async move { evens(k).sum::<u32>() } }, _k: PhantomData };
    println!("{} {}", go(l.get(9)), go(l.get(9)));
    let r: Pin<Box<dyn Future<Output = usize>>> = Box::pin(async { let mut t = Then::new(|n: u32| say("zz", n), |r: &Result<String, _>| r.as_ref().map_or(0, |s| s.len())); let a = t.run(1).await; match t.last { Some(Ok(s)) => a + s.len(), Some(Err(e)) => match e {}, None => 0 } });
    println!("{}", go(r));
}
