// Opaque types that a const or a static of another crate defines: a number, a tuple, closures; the program has the values evaluated again. Also through a crate in between.
//@ low.rs:
#![feature(type_alias_impl_trait)]
use std::fmt::Debug;
pub type Num = impl Copy + Debug;
#[define_opaque(Num)]
pub const FIVE: Num = 5i16;
pub const fn get() -> Num { FIVE }
pub type Pair = impl Copy + Debug;
#[define_opaque(Pair)]
pub static PAIR: Pair = (7u8, 300u16);
pub fn pair() -> Pair { PAIR }
pub type Fun = impl Fn(u32) -> u32 + Copy;
#[define_opaque(Fun)]
pub const FUN: Fun = |x| x + 1;
pub fn fun() -> Fun { FUN }
type Hidden = impl Fn(u32) -> u32;
#[define_opaque(Hidden)]
static HIDDEN: Hidden = |x| x * 2;
pub fn hidden(x: u32) -> u32 { HIDDEN(x) }
pub struct Two { pub n: Num, pub b: u8 }
// The closure is in a fn, which a constant calls.
pub type Add = impl Fn(u32) -> u32;
#[define_opaque(Add)] pub const fn add() -> Add { |x| x + 1 }
pub const ADD: Add = add();
pub fn added() -> u32 { ADD(4) }
pub const fn plain() -> impl Fn(u32) -> u32 + Copy { |x| x + 10 }
const fn len(_: &(impl Fn(u32) -> u32 + Copy)) -> usize { 3 }
pub const N: usize = len(&plain());
pub fn both() -> u32 { plain()(1) + N as u32 }
//@ mid.rs: low
pub use low::*;
pub static ALL: (Num, Pair) = (FIVE, PAIR);
pub const F: Fun = FUN;
pub fn mid(x: u32) -> u32 { F(x) + fun()(x) + hidden(x) }
//@ main.rs: low mid
use low::*;
static T: Two = Two { n: FIVE, b: 200 };
fn main() {
    println!("{:?} {:?} {:?} {:?} {}", FIVE, get(), PAIR, pair(), size_of::<Pair>());
    println!("{} {} {} {}", FUN(1), fun()(2), hidden(3), size_of::<Fun>());
    println!("{:?} {} {}", T.n, T.b, size_of::<Two>());
    println!("{} {} {}", low::add()(5), ADD(1), added());
    println!("{} {} {}", plain()(1), N, both());
    println!("{:?} {} {} {}", mid::ALL, mid::mid(5), mid::FUN(6), mid::F(7));
}
//@ expected
5 5 (7, 300) (7, 300) 4
2 3 6 0
5 200 4
6 2 5
11 3 14
(5, (7, 300)) 22 7 8
