#![feature(type_alias_impl_trait)]
use std::fmt::Debug;
type Num = impl Debug + Copy;
struct Pair { n: Num, b: u8 }
#[define_opaque(Num)] fn a() -> Num { 5i16 }
#[define_opaque(Num)] fn b() -> Pair { let n: Num = 6i16; Pair { n, b: 1 } }
#[define_opaque(Num)] fn c() -> Pair { Pair { n: 7i16, b: 2 } }
fn main() { println!("{:?} {:?} {:?} {}", a(), b().n, c().n, c().b); }
