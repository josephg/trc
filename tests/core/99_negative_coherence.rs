#![feature(with_negative_coherence, negative_impls, marker_trait_attr)]
// Overlaps that a negative impl denies, also through a supertrait, and impls of a `#[marker]` trait.
trait Bad { fn s(&self) -> i32; }
impl<T: Bad + ?Sized> Bad for &T { fn s(&self) -> i32 { (**self).s() } }
impl !Bad for &str {}
impl<T> !Bad for [T] {}
struct E;
impl Bad for E { fn s(&self) -> i32 { 7 } }
trait To { fn to(self) -> i32; }
impl<T: Bad> To for T { fn to(self) -> i32 { self.s() } }
impl To for &str { fn to(self) -> i32 { self.len() as i32 } }
trait Worse: Bad {}
struct W<T: ?Sized>(T);
trait Of { fn of(&self) -> i32; }
impl<T: Worse + ?Sized> Of for W<T> { fn of(&self) -> i32 { self.0.s() + 1 } }
impl<T> Of for W<[T]> { fn of(&self) -> i32 { self.0.len() as i32 } }
impl Worse for E {}
#[marker] trait Any2 {}
impl<T: Copy> Any2 for T {}
impl<T: Bad> Any2 for T {}
impl Any2 for i32 {}
impl Any2 for String {}
fn m<T: Any2>(_: T, n: i32) -> i32 { n }
fn main() {
    println!("{} {} {}", E.to(), (&E).to(), "four".to());
    let w: &W<[u8]> = &W([1u8, 2, 3]);
    println!("{} {}", W(E).of(), w.of());
    println!("{}", m(1i32, 1) + m(1u8, 2) + m(E, 4) + m(String::new(), 8));
}
