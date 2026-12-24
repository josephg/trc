// Opaque types in constants: in the result of a `const fn`, of a const and a static, in lengths of arrays, patterns and `const` blocks; and calls of a fn by itself that need what is behind its own type.
#![feature(type_alias_impl_trait)]
use std::fmt::Debug;
trait My: Copy { const A: usize; fn get(self) -> usize; }
impl My for u8 { const A: usize = 3; fn get(self) -> usize { self as usize } }
impl My for () { const A: usize = 1; fn get(self) -> usize { 9 } }
const fn yeet() -> impl My { 7u8 }
const fn none() -> impl My {}
const fn output<T: My>(_: T) -> usize { T::A }
const N: usize = output(yeet());
const ONE: usize = output(none());
type Fun = impl Fn(u32) -> u32;
#[define_opaque(Fun)]
const fn fun() -> Fun { |x| x + 1 }
const FUN: Fun = fun();
type Num = impl Debug + Copy;
#[define_opaque(Num)]
const FIVE: Num = 5i16;
#[define_opaque(Num)]
static SIX: Num = 6i16;
static MAYBE: [Option<Num>; 2] = [None, Some(FIVE)];
struct Pair { n: Num, b: u8 }
static PAIR: Pair = Pair { n: FIVE, b: 200 };
fn add(n: u32) -> impl Copy + Debug { if n == 0 { return 1u64; } let below: u64 = add(n - 1); below + n as u64 }
fn grow(n: usize) -> impl IntoIterator<Item = usize> { let mut l = vec![n]; if n > 0 { l.extend(grow(n - 1)); } l }
fn main() {
    let x = [0u8; output(yeet())];
    let y: [u8; const { output(none()) + N }] = [2; 4];
    println!("{x:?} {y:?} {N} {ONE} {}", const { output(yeet()) });
    println!("{} {}", yeet().get(), none().get());
    match 1 { ONE => println!("one"), _ => println!("other") }
    println!("{} {}", FUN(4), fun()(5));
    println!("{FIVE:?} {SIX:?} {MAYBE:?} {:?} {} {}", PAIR.n, PAIR.b, size_of::<Pair>());
    println!("{:?} {:?}", add(4), grow(3).into_iter().collect::<Vec<_>>());
}
