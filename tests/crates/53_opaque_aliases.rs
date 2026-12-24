// `type A = impl Trait` of another crate: values, structs, statics and enums made of it, one with parameters, and `type IntoIter = impl Iterator` in an impl.
//@ lib.rs:
#![feature(type_alias_impl_trait, impl_trait_in_assoc_type)]
use std::fmt::Debug;
pub type Num = impl Debug + Copy;
#[define_opaque(Num)] pub const fn num(x: i16) -> Num { x }
pub struct Pair { pub n: Num, pub b: u8, pub c: u32 }
pub enum En { A(u8, Pair), C }
#[define_opaque(Num)] pub const fn pair() -> Pair { Pair { n: 5i16, b: 6, c: 7 } }
pub static ST: Pair = pair();
pub const CO: Num = num(9);
pub type Adder<T: Copy> = impl Fn(T) -> (T, u32) + Clone;
#[define_opaque(Adder)] pub fn adder<T: Copy>(k: u32) -> Adder<T> { move |x| (x, k) }
pub struct Evens(pub Vec<u32>);
impl IntoIterator for Evens { type Item = u32; type IntoIter = impl Iterator<Item = u32>; fn into_iter(self) -> Self::IntoIter { self.0.into_iter().filter(|x| x % 2 == 0) } }
#[inline] pub fn touch(p: &mut Pair) -> u32 { p.b += 1; p.c + p.b as u32 }
//@ main.rs: lib
use lib::*;
struct Own { p: Pair, z: u8, a: Adder<u64> }
fn main() {
    let mut p = pair(); println!("{:?} {} {} {}", p.n, p.b, p.c, 0);
    println!("{}", touch(&mut p)); let q = Pair { n: num(3), b: 1, c: 2 }; println!("{:?} {} {}", q.n, q.b, q.c);
    println!("{:?} {} {} {:?}", ST.n, ST.b, ST.c, CO);
    let mut o = Own { p: q, z: 9, a: adder(4) }; o.p.b = 77; println!("{} {} {:?} {}", o.z, o.p.b, (o.a.clone())(8), size_of::<Pair>());
    match En::A(3, o.p) { En::A(x, p) => println!("{x} {} {}", p.b, p.c), En::C => {} }
    let mut s = 0; for x in Evens(vec![1, 2, 3, 4]) { s += x; } println!("{s}");
}
//@ expected
5 6 7 0
14
3 1 2
5 6 7 9
9 77 (8, 4) 8
3 77 2
6
