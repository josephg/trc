// One impl may compare a type with more than itself, so the right side of `==` is not expected to have the type of the left one.
use std::fmt::Debug;
trait V { fn v(&self) -> i32; } impl V for u8 { fn v(&self) -> i32 { *self as i32 } } impl V for (i32, u8) { fn v(&self) -> i32 { self.0 } } impl V for P { fn v(&self) -> i32 { 9 } }
#[derive(Debug)] struct W<T>(T);
#[derive(Debug)] struct P;
impl<T: V, U: V> PartialEq<W<U>> for W<T> { fn eq(&self, o: &W<U>) -> bool { print!("{}={} ", self.0.v(), o.0.v()); self.0.v() == o.0.v() } }
impl<T: V, U: V> PartialOrd<W<U>> for W<T> { fn partial_cmp(&self, o: &W<U>) -> Option<std::cmp::Ordering> { self.0.v().partial_cmp(&o.0.v()) } }
impl<T: V> PartialEq<T> for P { fn eq(&self, o: &T) -> bool { o.v() == 9 } }
#[derive(Debug)] struct Two<T>(T); impl PartialEq for Two<u8> { fn eq(&self, _: &Two<u8>) -> bool { true } } impl PartialEq<Two<i8>> for Two<u8> { fn eq(&self, _: &Two<i8>) -> bool { false } }
fn mk() -> u8 { 3 }
fn cmp<A: PartialEq<B> + Debug, B: Debug>(a: A, b: B) -> bool { a == b }
fn main() {
    println!("{}", W(1u8) == W((1i32, 2u8))); let (a, b) = (W(3u8), W((3i32, 2u8))); println!("{}", a == b); println!("{}", W(mk()) != W((4, mk())));
    assert_eq!(a, b); assert_eq!(W(mk()), W((3, 2u8)), "x"); assert!(W(mk()) != W((1, 2u8))); println!("{} {}", W(1u8) < W((2, 1u8)), W(1u8) >= W((2, 1u8)));
    println!("{} {} {}", P == 9u8, P == P, P == (9, 1u8)); println!("{} {}", Two(1u8) == Two(-1i8), Two(1u8) == Two(mk())); println!("{}", cmp(W(1u8), W((1, 1u8))));
    println!("{} {} {}", Some(3) == None, Ok::<u8, String>(3) == Err("a".into()), Some(vec![1u8]) == Some(Vec::new()));
}
