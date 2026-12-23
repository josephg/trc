#![feature(adt_const_params, unsized_const_params)]
#![allow(incomplete_features)]
// Constants of structs, enums with fields, tuples, arrays, references and `str` as generic arguments.
use std::marker::ConstParamTy;
#[derive(PartialEq, Eq, ConstParamTy, Clone, Copy, Debug)] struct Opt { a: bool, b: u32, c: Kind }
#[derive(PartialEq, Eq, ConstParamTy, Clone, Copy, Debug)] enum Kind { No, One(u8), Two { x: i64, y: char } }
impl Opt { const Z: Opt = Opt { a: false, b: 0, c: Kind::No }; const Y: Opt = Opt { a: true, ..Self::Z }; }
struct S<const O: Opt>;
impl<const O: Opt> S<O> { const N: u32 = O.b + 1; fn get(&self) -> u32 { if O.a { 100 + O.b } else { O.b } } fn kind() -> i64 { match O.c { Kind::No => -1, Kind::One(n) => n as i64, Kind::Two { x, y } => x + y as i64 } } }
trait T { fn t() -> i32; }
impl T for S<{ Opt::Z }> { fn t() -> i32 { 1 } }
impl T for S<{ Opt::Y }> { fn t() -> i32 { 2 } }
fn name<const N: &'static str>() -> usize { println!("{N} {}", N.len()); N.len() }
fn arr<const A: [u16; 3]>() -> u16 { A[0] + A[1] * A[2] }
fn tup<const P: (u8, bool)>() -> (u8, bool) { P }
fn sl<const L: &'static [u8]>() -> u8 { let mut n = 0; for x in L { n += x; } n }
struct D<const O: Opt = { Opt::Y }>;
impl<const O: Opt> D<O> { fn o() -> Opt { O } }
struct E<const O: u32 = { 1 + 2 }>;
impl<const O: u32> E<O> { fn o() -> u32 { O } }
fn main() {
    println!("{} {} {}", S::<{ Opt { a: true, b: 7, c: Kind::One(3) } }>.get(), S::<{ Opt { a: false, b: 7, c: Kind::No } }>.get(), S::<{ Opt { b: 41, ..Opt::Y } }>::N);
    println!("{} {}", S::<{ Opt { a: true, b: 7, c: Kind::One(3) } }>::kind(), S::<{ Opt { a: true, b: 7, c: Kind::Two { x: -9, y: 'a' } } }>::kind());
    println!("{} {}", <S<{ Opt::Y }> as T>::t(), <S<{ Opt { a: false, b: 1 - 1, c: Kind::No } }> as T>::t());
    println!("{} {} {:?} {}", name::<"hello">() + name::<"">(), arr::<{ [1, 2, 3] }>(), tup::<{ (4, true) }>(), sl::<{ &[1, 2, 3] }>());
    println!("{:?}", <D>::o());
    println!("{}", <E>::o());
    let s: S<{ Opt { a: true, ..Opt::Z } }> = S::<{ Opt::Y }>; println!("{}", s.get());
}
