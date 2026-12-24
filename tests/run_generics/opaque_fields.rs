// Types made of `type A = impl Trait`, whose layout is known only after the fns that define it: fields behind it, in structs, tuples, arrays, enums and generic types, in these fns, others, and statics.
#![feature(type_alias_impl_trait)]
use std::fmt::Debug;
type Num = impl Debug + Copy;
struct Pair { n: Num, b: u8, c: u32 }
struct Two(u8, Pair, [Pair; 2], (Pair, u8));
enum En { A(u8, Pair), B { x: Option<Pair>, y: u64 }, C }
struct Gen<T> { t: T, n: Num, z: u8 }
#[define_opaque(Num)] fn f() -> u8 { let mut p = Pair { n: 77i16, b: 200, c: 4 }; p.b += 1; let n: i16 = p.n; println!("{n} {} {}", p.b, p.c); p.b }
fn g(p: &mut Pair) -> u32 { p.b = 9; p.c + p.b as u32 }
#[define_opaque(Num)] fn h() -> Pair { Pair { n: 78i16, b: 200, c: 4 } }
#[define_opaque(Num)] fn two(k: u32) -> (Two, En) {
    let pair = |b| Pair { n: 79i16, b, c: 6 };
    let mut t = Two(1, pair(2), [pair(3), pair(4)], (pair(5), 7));
    t.2[1].b += t.3.1; t.1.c = 88;
    let q = Gen { t: 5u64, n: 3i16, z: 4 }; println!("{} {} {:?}", q.t, q.z, q.n);
    let e = match k { 0 => En::A(5, pair(6)), 1 => En::B { x: Some(pair(8)), y: 1 << 40 }, 2 => En::B { x: None, y: 3 }, _ => En::C };
    match &e { En::A(a, p) => println!("A {a} {}", p.b), En::B { x: Some(p), y } => println!("B {} {y}", p.b), En::B { y, .. } => println!("none {y}"), En::C => println!("C") }
    (t, e)
}
static ST: Pair = { let mut x = h2(); x.b += 1; x };
#[define_opaque(Num)] const fn h2() -> Pair { Pair { n: 78i16, b: 200, c: 4 } }
static EN: [En; 2] = [En::A(3, h2()), En::C];
fn main() {
    println!("{}", f()); let mut p = h(); println!("{} {:?} {}", g(&mut p), p.n, p.c);
    for k in 0..4 { let (t, e) = two(k); println!("{} {} {} {:?} {} {}", t.0, t.1.c, t.2[1].b, t.2[0].n, t.3.0.b, t.3.1); match e { En::A(a, p) => println!("A {a} {}", p.b), En::B { x: Some(p), y } => println!("B {} {y}", p.b), En::B { y, .. } => println!("none {y}"), En::C => println!("C") } }
    println!("{} {}", ST.b, ST.c); if let [En::A(x, p), En::C] = &EN { println!("{x} {} {}", p.b, p.c); }
    let q = Gen { t: 5u8, n: p.n, z: 4 }; println!("{} {} {:?} {} {}", q.t, q.z, q.n, size_of::<En>(), size_of::<Gen<u8>>());
}
