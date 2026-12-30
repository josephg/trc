// What real crates do with lifetimes: a coroutine that gives a type which may not live long (tokio-util), a bound by the
// trait of an associated type (clap), `Self` with its lifetimes for the parameter of a closure (granit-parser).
#![allow(warnings)]
use std::future::Future;
fn kept<F: Future<Output = Vec<T>> + 'static, T>(f: F) {}
fn empty<T>() { kept::<_, T>(async { unreachable!() }) }

trait Parser: Clone + 'static { type Value: Clone; fn map<T, F: Fn(Self::Value) -> T>(self, f: F) -> Mapped<Self, F> { Mapped(self, f) } }
struct Mapped<P, F>(P, F);
trait Factory { type Parser; fn parser() -> Self::Parser; }
struct Wrapped<T>(T);
impl<T: Factory> Factory for Wrapped<T> where T::Parser: Parser<Value = T> {
    type Parser = Mapped<T::Parser, fn(T) -> Self>;
    fn parser() -> Self::Parser { T::parser().map(Wrapped) }
}

struct Scanner<'i, T> { at: usize, text: &'i str, more: Vec<T>, found: Option<&'i str> }
impl<'i, T> Scanner<'i, T> {
    fn step(&mut self) { self.found = Some(&self.text[self.at..]); self.at += 1 }
    fn skip(&mut self) { let step = |this: &mut Self| { this.step(); this.more.clear() }; step(self); step(self) }
}
fn main() {
    let mut s = Scanner::<u8> { at: 0, text: "abc", more: vec![], found: None };
    s.skip();
    println!("{} {:?}", s.at, s.found)
}
// rayon-core: what a scoped thread borrows lives longer than the scope, which has a lifetime of each call.
fn scoped<W: Fn(u8) + Sync>(wrapper: W) {
    std::thread::scope(|scope| {
        let mut start = |n: u8| { std::thread::Builder::new().spawn_scoped(scope, || wrapper(1)).unwrap(); };
        start(1);
        start(2)
    })
}
