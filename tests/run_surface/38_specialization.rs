#![feature(specialization)]
#![allow(incomplete_features)]
// Impls that specialize others: which one is taken, what is inherited, `default` types and consts.
extern "C" { fn putchar(c: i32) -> i32; }
fn num(n: u64) { if n > 9 { num(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
fn p(l: &[u64]) { for i in 0..l.len() { num(l[i]); unsafe { putchar(32); } } unsafe { putchar(10); } }

trait Name { fn name(&self) -> u64; fn twice(&self) -> u64 { self.name() * 2 } const K: u64; }
impl<T> Name for T { default fn name(&self) -> u64 { 1 } default fn twice(&self) -> u64 { self.name() * 3 } default const K: u64 = 10; }
impl<T: Copy> Name for T { default fn name(&self) -> u64 { 2 } default const K: u64 = 20; }
impl Name for u8 { fn name(&self) -> u64 { 3 } const K: u64 = 30; }
impl<T: Copy> Name for [T; 2] { fn name(&self) -> u64 { 77 + T::K } }
struct S; #[derive(Clone, Copy)] struct C;
fn gen<T>(t: &T) -> u64 { t.name() * 100 + T::K }
fn gcopy<T: Copy>(t: T) { p(&[t.name(), t.twice(), <T as Name>::K]) }

trait Out { type O; fn out(self) -> Self::O; }
impl<T> Out for T { default type O = u64; default fn out(self) -> Self::O { loop {} } }
impl Out for u8 { type O = bool; fn out(self) -> bool { self > 3 } }
impl<T> Out for (T, T) { type O = T; fn out(self) -> T { self.1 } }
fn size<T: Out>() -> u64 { std::mem::size_of::<T::O>() as u64 }

// As in core: a fast way for some iterators.
trait Ext<A> { fn ext(&mut self, a: A) -> u64; }
struct V(u64);
impl<I: Iterator<Item = u64>> Ext<I> for V { default fn ext(&mut self, a: I) -> u64 { for x in a { self.0 += x; } self.0 } }
impl Ext<std::ops::Range<u64>> for V { fn ext(&mut self, a: std::ops::Range<u64>) -> u64 { self.0 += 1000 * (a.end - a.start); self.0 } }
fn go<I: Iterator<Item = u64>>(v: &mut V, i: I) -> u64 { <V as Ext<I>>::ext(v, i) }

struct W<T>(T);
trait Deep { fn deep(&self) -> u64; }
impl<T> Deep for T { default fn deep(&self) -> u64 { 1 } }
impl<T> Deep for W<T> { default fn deep(&self) -> u64 { 100 + self.0.deep() } }
impl Deep for W<u32> { fn deep(&self) -> u64 { 200 + self.0 as u64 } }

const N: usize = <u8 as Name>::K as usize;
static ARR: [u8; <u8 as Name>::K as usize] = [1; N];
fn main() {
    p(&[S.name(), S.twice(), S::K, C.name(), C.twice(), C::K, 5u8.name(), 5u8.twice(), <u8 as Name>::K]);
    p(&[[1u8, 2].name(), [1u8, 2].twice(), <[u8; 2] as Name>::K, [C, C].name()]);
    p(&[gen(&S), gen(&C), gen(&5u8), gen(&[S, S]), gen(&[C, C]), gen(&"x")]);
    gcopy(5u8); gcopy([5u8, 5]); gcopy('c');
    p(&[size::<S>(), size::<u8>(), size::<(u16, u16)>(), size::<(u16, u8)>(), 7u8.out() as u64, (3u64, 4u64).out()]);
    let mut v = V(1);
    p(&[go(&mut v, 0..4), go(&mut v, (0..4).map(|x| x))]);
    p(&[5u8.deep(), W(5u8).deep(), W(5u32).deep(), W(W(5u32)).deep(), W(W(W(5u32))).deep()]);
    let default = ARR.len() as u64; p(&[default]);
}
