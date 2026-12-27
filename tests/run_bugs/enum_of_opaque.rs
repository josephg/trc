// The first fn that tells what is in the opaque type makes an enum that holds it: whether that enum is a plain number is
// asked without its layout.
#![feature(type_alias_impl_trait)]
type Num = impl std::fmt::Debug + Copy;
struct Pair { n: Num, b: u8, c: u32 }
struct Two(u8, Pair, [Pair; 2], (Pair, u8));
enum En { A(u8, Pair), B { x: Option<Pair>, y: u64 }, C }
struct Gen<T> { t: T, n: Num, z: u8 }
#[define_opaque(Num)] fn two(k: u32) -> En { match k { 0 => En::A(5, Pair { n: 79i16, b: 1, c: 6 }), 1 => En::B { x: None, y: 3 }, _ => En::C } }
static ST: Pair = { let mut x = h2(); x.b += 1; x };
#[define_opaque(Num)] const fn h2() -> Pair { Pair { n: 78i16, b: 200, c: 4 } }
static EN: [En; 2] = [En::A(3, h2()), En::C];
fn main() { let _t = two(0); println!("{} {}", ST.b, ST.c); if let [En::A(x, p), En::C] = &EN { println!("{x} {} {}", p.b, p.c); } }
