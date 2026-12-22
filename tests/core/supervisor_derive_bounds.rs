extern "C" { fn putchar(c: i32) -> i32; } fn out(n: i64) { if n > 9 { out(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
trait Src { type Out; fn get(&self) -> Self::Out; } #[derive(Clone, Copy, PartialEq, Debug)] struct Two; impl Src for Two { type Out = i64; fn get(&self) -> i64 { 2 } }
#[derive(Clone, PartialEq, Debug)] struct W<S: Src> where S::Out: Copy { s: S, last: Option<S::Out>, n: u8 }
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default, Hash, Debug)] struct G<T, U = u8> { t: T, u: U } #[derive(Clone, Debug)] struct P<I: Iterator> { it: I, peek: Option<Option<I::Item>> }
impl<I: Iterator> P<I> { fn peek(&mut self) -> Option<&I::Item> { let it = &mut self.it; self.peek.get_or_insert_with(|| it.next()).as_ref() } }
#[derive(Clone, PartialEq)] enum T<'a, S: Src + 'a> { Leaf(S::Out), Pair(&'a T<'a, S>, &'a T<'a, S>) }
fn dep<S: Src<Out = i64>>(t: &T<S>) -> i64 { match t { T::Leaf(x) => *x, T::Pair(a, b) => dep(a) * 10 + dep(b) } }
fn main() { let w = W { s: Two, last: Some(Two.get()), n: 1 }; let mut v = w.clone(); out((v == w) as i64); v.last = None; out((v == w) as i64); out((G { t: 1, u: 2 } < G { t: 1, u: 3 }) as i64 + G::<i64>::default().t); let a = [4, 5]; let mut p = P { it: a.iter(), peek: None }; out(**p.peek().unwrap()); let mut q = p.clone(); q.peek = None; out(**q.peek().unwrap()); let l: T<Two> = T::Leaf(7); let r = T::Pair(&l, &l); out(dep(&T::Pair(&r, &l))); out((r == r.clone()) as i64); let c = cfg_select! { unix => { 1 } _ => { 0 } }; out(c); }
