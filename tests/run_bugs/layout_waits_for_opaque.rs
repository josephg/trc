// The layout of a type needs the body of the fn that tells what is in it, and that body needs the same layout.
#![feature(type_alias_impl_trait)]
use std::fmt::Debug;
type Num = impl Debug + Copy;
struct Pair { n: Num, b: u8, c: u32 }
enum En { A(u8, Pair), B { x: Option<Pair>, y: u64 }, C }
#[define_opaque(Num)] fn two(k: u32) -> En { match k { 0 => En::A(5, Pair { n: 79i16, b: 6, c: 6 }), 1 => En::B { x: None, y: 3 }, _ => En::C } }
#[define_opaque(Num)] pub fn h() -> Pair { Pair { n: 78i16, b: 200, c: 4 } }
static ST: Pair = { let mut x = h2(); x.b += 1; x };
static EN: [En; 2] = [En::A(3, h2()), En::C];
#[define_opaque(Num)] const fn h2() -> Pair { Pair { n: 78i16, b: 200, c: 4 } }
fn main() { let p = h(); println!("{:?} {} {}", p.n, p.b, p.c); if let En::A(x, _) = two(0) { println!("{x} {}", size_of::<En>()); } }
