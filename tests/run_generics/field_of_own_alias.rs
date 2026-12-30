#![feature(type_alias_impl_trait)]
type Num = impl std::fmt::Debug + Copy; struct P { n: Num, b: u8 }
#[define_opaque(Num)] fn f() -> u8 { let p = P { n: 7i16, b: 1 }; let n: i16 = p.n; n as u8 + p.b }
fn main() { println!("{}", f()); }
