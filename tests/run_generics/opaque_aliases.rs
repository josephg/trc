// `type A = impl Trait`, also with parameters, defined by several fns, in fields, by an alias in a body, and `type A = impl Trait` in impls.
#![feature(type_alias_impl_trait, impl_trait_in_assoc_type)]
use std::fmt::Debug;
use std::iter::{once, Chain};
pub type Foo = impl std::fmt::Display;
#[define_opaque(Foo)]
pub fn foo() -> Foo { "foo" }
pub type Bar = impl std::fmt::Display;
#[define_opaque(Bar)]
pub fn bar1() -> Bar { "bar1" }
#[define_opaque(Bar)]
pub fn bar2() -> Bar { "bar2" }
pub type MyIter<T> = impl Iterator<Item = T>;
#[define_opaque(MyIter)]
pub fn my_iter<T>(t: T) -> MyIter<T> { std::iter::once(t) }
#[define_opaque(MyIter)]
fn my_iter3<U, V>(_: V, u: U) -> MyIter<U> { std::iter::once(u) }
type I<A> = Chain<A, impl Iterator<Item = &'static str>>;
#[define_opaque(I)]
fn test2<A: Iterator<Item = &'static str>>(x: A) -> I<A> { x.chain(once("5")) }
type Num = impl Debug + Copy;
#[define_opaque(Num)]
fn num() -> Num { 7u8 }
#[define_opaque(Num)]
fn plus(x: Num) -> Num { let y: u8 = x; y + 1 }
#[define_opaque(Num)]
fn set(mut x: Num) -> u8 { x = 22; x }
struct Holds { a: Num, b: u16, c: Option<Foo> }
type Clo = impl Fn(u32) -> u32;
#[define_opaque(Clo)]
fn clo(k: u32) -> Clo { move |x| x * k }
struct Keep(Clo);
trait Tr { type Out: Debug; type It: Iterator<Item = u32>; fn out(&self) -> Self::Out; fn it(self) -> Self::It; }
impl Tr for u32 {
    type Out = impl Debug;
    type It = impl Iterator<Item = u32>;
    fn out(&self) -> Self::Out { (*self, "x") }
    fn it(self) -> Self::It { (0..self).map(|x| x * x) }
}
impl<T: Clone + Debug> Tr for Vec<T> {
    type Out = impl Debug;
    type It = impl Iterator<Item = u32>;
    fn out(&self) -> Self::Out { self.iter().cloned().rev().collect::<Vec<_>>() }
    fn it(self) -> Self::It { let n = self.len() as u32; std::iter::once(n) }
}
fn local() -> String { type L = impl Debug; let x: L = 5u64; fn show(l: L) -> String { format!("{l:?}") } show(x) }
fn main() {
    println!("{} {} {}", foo(), bar1(), bar2());
    let mut x = bar1();
    print!("{x} "); x = bar2(); println!("{x}");
    println!("{:?} {:?}", my_iter(42u8).collect::<Vec<u8>>(), my_iter3((), "s").collect::<Vec<_>>());
    println!("{:?}", test2(["1", "3"].iter().cloned()).collect::<Vec<_>>());
    println!("{:?} {:?} {}", num(), plus(plus(num())), set(num()));
    let h = Holds { a: plus(num()), b: 500, c: Some(foo()) };
    println!("{:?} {} {} {}", h.a, h.b, h.c.unwrap(), std::mem::size_of::<Holds>() / std::mem::size_of::<usize>());
    let k = Keep(clo(3)); println!("{}", (k.0)(14));
    println!("{:?} {:?}", 5u32.out(), 5u32.it().collect::<Vec<_>>());
    println!("{:?} {:?}", vec!['a', 'b'].out(), vec![1.5].it().collect::<Vec<_>>());
    println!("{}", local());
}
