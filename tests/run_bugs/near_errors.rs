// Parameters that count as used, patterns and names close to those that are errors, derives of Copy and Clone.
use std::marker::PhantomData;
struct Rec<T: 'static> { v: T, n: Option<&'static Rec<T>> }
struct P<T>(PhantomData<T>); struct Q<T>(*const T, fn(T)); struct R<T>(PhantomData<fn() -> T>); struct N<T> { p: P<T> } struct M<const K: usize>; struct M2<T, const K: usize>([T; K]);
trait Tr { type A; } struct W<T: Tr>(T::A); struct Lz<T, F: Fn() -> T>(F); struct It<I: Iterator<Item = T>, T>(I);
#[derive(Clone, Copy)] struct CP<T>(PhantomData<T>, *const T, fn(T) -> T, [T; 3], (T, Option<T>));
#[derive(Clone, Copy)] enum L<T: 'static> { A(T), B { x: &'static T }, C }
#[derive(Clone)] struct Mt<T>(T, Option<P2<T>>); #[derive(Clone)] struct P2<T>(T);
#[derive(Clone)] struct SelfRef<'a>(Option<&'a SelfRef<'a>>, &'a str, &'a [u8]);
struct Hand; impl Clone for Hand { fn clone(&self) -> Self { Hand } } #[derive(Clone)] struct UseHand(Hand, [Hand; 2], (Hand, u8));
#[derive(Clone, Copy)] struct Hc(Hd); struct Hd; impl Clone for Hd { fn clone(&self) -> Self { *self } } impl Copy for Hd {}
mod m { pub fn f() {} pub mod n { pub struct U; } } use m::{}; use m::n::{}; use std::{}; use std::mem::{};
extern "C" { fn exit(_: i32); fn abs(n: i32) -> i32; }
trait T1 { fn a(&self, _: u8); fn b(_: u8, x: u16); fn c(mut self) where Self: Sized {} fn d((a, b): (u8, u8)) {} }
fn main() { let x = 3; let &y = &x; let &mut ref z = &mut 4; let &&w = &&5; let &&mut v = &&mut 6; let f = |&(a, b): &(u8, u8)| a + b; assert!(y + *z + w + v == 18 && f(&(1, 2)) == 3);
 for &q in [1, 2].iter() { assert!(q > 0); } if let Some(&u) = Some(&7) { assert!(u == 7); } let k = 'a: loop { break 'a 1 }; assert!(k == 1); 'r#loop: loop { break 'r#loop } let _ = UseHand(Hand, [Hand, Hand], (Hand, 1)).clone(); unsafe { exit(0) } }
