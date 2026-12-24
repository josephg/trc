// An impl of an auto trait with a parameter that only the output of a closure settles.
use std::{pin::Pin, task::Poll};
struct RepeatWith<F> { repeater: F }
impl<A, F: FnMut() -> A> Unpin for RepeatWith<F> {}
trait Stream { type Item; fn poll_next(self: Pin<&mut Self>) -> Poll<Option<Self::Item>>; }
impl<A, F: FnMut() -> A> Stream for RepeatWith<F> {
    type Item = A;
    fn poll_next(mut self: Pin<&mut Self>) -> Poll<Option<Self::Item>> { Poll::Ready(Some((&mut self.repeater)())) }
}
struct Of<I>(I, std::marker::PhantomPinned);
impl<T, I: Iterator<Item = T>> Unpin for Of<I> {}
fn need<T: Unpin>(_: &T) {}
fn generic<A, F: FnMut() -> A>(f: F) -> RepeatWith<F> { let r = RepeatWith { repeater: f }; need(&r); r }
fn items<I: Iterator>(i: I) { let o = Of(i, std::marker::PhantomPinned); need(&o); println!("{}", o.0.count()); }
fn main() {
    let mut n = 0;
    let mut s = RepeatWith { repeater: || { n += 1; n } };
    need(&s);
    for _ in 0..3 { if let Poll::Ready(x) = Pin::new(&mut s).poll_next() { println!("{x:?}"); } }
    need(&Of([1u8].into_iter(), std::marker::PhantomPinned));
    items(0..5);
    println!("{:?}", Pin::new(&mut generic(|| "text")).poll_next());
}
