// `trait A = B + C;` stands for its bounds: in bounds, objects and `use`.
#![feature(trait_alias)]
#![allow(dead_code)]
trait Both = Clone + PartialEq;
trait Bytes = Iterator<Item = u8>;
trait Of<T> = Iterator<Item = T>;
trait Words = Of<u16>;
trait Eats<T> = Send where T: PartialEq<Self>;
trait Call = Fn(&Name) -> u8;
trait Nothing =;
trait Loose<T: ?Sized> = where T: Size;
struct Name(u8);
trait Size { fn size(&self) -> usize; }
impl Size for str { fn size(&self) -> usize { self.len() } }
impl Size for u8 { fn size(&self) -> usize { 1 } }
trait Sizes = Size + Send;
trait Twice = Sizes + Nothing;
fn both<T: Both>(x: &T) -> bool { let y = x.clone(); y == *x }
fn sum(l: impl Bytes) -> u32 { let mut n = 0; for x in l { n += x as u32; } n }
fn words<T>(mut l: T) -> u16 where T: Words { l.next().unwrap() + l.next().unwrap() }
fn eats(x: &impl Eats<i32>) -> bool { 22_i32 == *x }
fn call(f: impl Call) -> u8 { f(&Name(3)) }
fn nothing<T: ?Sized + Nothing>(x: &T) -> usize { std::mem::size_of_val(x) }
fn loose<T: ?Sized, U: Loose<T>>(x: &T, _: U) -> usize { x.size() }
fn obj(x: &dyn Sizes) -> usize { x.size() }
fn same(x: &(dyn Size + Send)) -> usize { obj(x) }
fn iter(x: &mut dyn Bytes) -> u8 { x.next().unwrap() }
fn dcall(f: &dyn Call) -> u8 { f(&Name(4)) }
fn twice(x: Box<dyn Twice + Sync>) -> usize { x.size() }
struct Has<T: Both>(T);
impl<T: Both> Has<T> { fn eq(&self) -> bool { both(&self.0) } }
trait Super: Both { fn dup(&self) -> (Self, Self) { (self.clone(), self.clone()) } }
impl Super for u8 {}
mod inner { pub trait Foo { fn foo(&self) -> u8 { 7 } fn new() -> u8 { 8 } } impl Foo for u8 {} pub trait Bar = Foo; pub trait Far = Bar + Send; }
mod user { use super::inner::Far; pub fn f() -> u8 { 1u8.foo() + u8::new() } fn g<T: Far>(x: T) -> u8 { x.foo() + T::new() } pub fn h() -> u8 { g(2u8) } }
fn main() {
    assert!(both(&3u8) && both(&"a") && Has(3).eq());
    assert!(sum(0..5u8) == 10 && words(4..9u16) == 9);
    assert!(eats(&22) && !eats(&3));
    assert!(call(|n| n.0 + 1) == 4 && dcall(&|n| n.0) == 4);
    assert!(nothing("abc") == 3 && loose("ab", ()) == 2);
    assert!(obj(&1u8) == 1 && same(&1u8) == 1 && twice(Box::new(1u8)) == 1 && iter(&mut (3..4)) == 3);
    assert!(3u8.dup() == (3, 3) && user::f() == 15 && user::h() == 15);
}
