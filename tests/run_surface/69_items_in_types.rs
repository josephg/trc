// Items in the blocks that are constants in types and discriminants.
#![allow(dead_code)]
trait Uto { fn u(&self) -> u8 { 3 } } struct Test;
type A = [u32; { impl Uto for Test {} 2 }];
type G = Girder<{ fn three() -> usize { 3 } const N: usize = 3; N }>; struct Girder<const N: usize>;
enum E { A = { enum F { B = 5 } F::B as isize }, D = 11 }
#[repr(u8)] enum H { C { x: u8 } = { const Q: u8 = 9; Q }, D }
struct S([u8; { struct Z(u32); std::mem::size_of::<Z>() }]);
struct T { a: u8, b: [u16; { const fn f(x: usize) -> usize { x + 1 } f(4) }], c: fn() -> [u8; { const K: usize = 1; K }] }
trait X<const N: i32> { const M: i32 = N; } impl X<1> for u8 {}
fn hello<T: X<{ const fn hello() -> i32 { 1 } hello() }>>(_: T) -> i32 { T::M }
trait As { type Y; } impl As for () { type Y = [u8; { use std::mem::size_of as s; s::<u16>() }]; }
fn arg(_: [u8; { struct D { bar: () } 0 }]) -> [u8; { static V: u8 = 0; 1 }] { [4] }
union U { a: [u8; { type W = u64; std::mem::size_of::<W>() }], b: u8 }
macro_rules! m { ($n:ident, $e:expr) => { struct $n([u8; { const H: usize = $e; H }]); }; } m!(M, 7);
fn main() {
    let a: A = [1, 2]; assert!(a[1] == 2 && Test.u() == 3); let _: G = Girder::<3>;
    assert!(E::A as u8 == 5 && unsafe { *(&H::C { x: 1 } as *const H as *const u8) } == 9 && std::mem::size_of::<S>() == 4);
    let t = T { a: 1, b: [0; 5], c: || [8] }; assert!((t.c)()[0] == 8 && t.b.len() == 5 && hello(3u8) == 1);
    let y: <() as As>::Y = [1, 2]; assert!(y[1] == 2 && arg([])[0] == 4 && std::mem::size_of::<(U, M)>() == 15);
}
