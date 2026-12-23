// Two calls of a fn that returns `impl Trait`, with arguments still open: what is known of one says nothing of the other.
trait Ps<I, O> { fn next(&mut self, i: &mut I) -> Option<O>; }
impl<I, O, F: FnMut(&mut I) -> Option<O>> Ps<I, O> for F { fn next(&mut self, i: &mut I) -> Option<O> { self(i) } }
impl<I, A, B, P: Ps<I, A>, Q: Ps<I, B>> Ps<I, (A, B)> for (P, Q) { fn next(&mut self, i: &mut I) -> Option<(A, B)> { Some((self.0.next(i)?, self.1.next(i)?)) } }
trait Has<T> { fn has(&self, t: &T) -> bool; } impl<T: PartialEq, const N: usize> Has<T> for [T; N] { fn has(&self, t: &T) -> bool { self.contains(t) } }
fn one<I: Iterator, S: Has<I::Item>>(s: S) -> impl Ps<I, I::Item> { move |i: &mut I| i.next().filter(|t| s.has(t)) }
fn opt<I: Clone, O, P: Ps<I, O>>(mut p: P) -> impl Ps<I, Option<O>> { move |i: &mut I| { let old = i.clone(); let r = p.next(i); if r.is_none() { *i = old; } Some(r) } }
fn main() {
    let mut i = "+e-x".chars();
    println!("{:?}", (one(['+', '-']), opt(one(['e', 'E']))).next(&mut i)); println!("{:?}", (one(['+', '-']), opt(one(['e', 'E']))).next(&mut i)); println!("{}", i.as_str());
}
