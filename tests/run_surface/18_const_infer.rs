// Lengths that are found by inference: `_` in lengths, patterns.
fn foo() -> [u8; 3] { let x: [u8; _] = [0; _]; x }
fn lib() -> [u8; 10] { let s: [u8; 10]; s = [7; _]; s }
struct D(i32); impl Drop for D { fn drop(&mut self) { unsafe { L += self.0 } } } static mut L: i32 = 0;
struct Q<const N: usize> { d: [D; N], after: u64 }
fn mk<const N: usize>() -> Q<N> { const K: D = D(1); Q { d: [K; _], after: 77 } }
fn arr<const N: usize>(x: i64) -> [i64; N] { let y = 5u8; let a = [x; _]; let z = 6u8; if y + z != 11 { panic!() } a }
fn main() { assert!(cast() == 41); both(); assert_eq!([0; _], foo()); if lib()[9] != 7 { panic!() }
  { let q = mk::<5>(); if q.after != 77 { panic!() } } unsafe { if L != 5 { panic!() } }
  let [a, b, c] = arr(4); if a + b + c != 12 { panic!() }
  let (mut x, mut y) = (0i64, 0i64); [x, y] = arr(3); if x + y != 6 { panic!() }
  let _: u8; }
// Variants of a generic enum with values of their own, cast at once.
pub enum R<const N: u16> { F = 40, G }
#[allow(dead_code)] fn cast() -> u8 { let z: u8 = 1; let b: u8 = R::<0>::G as u8; let y: u8 = 2; assert!(b == 41 && z + y == 3); b }
// A type and a parameter of one name: in a list of arguments the type is meant.
mod same { pub struct N; pub struct Foo<const N: usize = 1, T = N>(pub T); impl Foo { pub fn new() -> Self { Foo(N) } } }
#[allow(dead_code)] fn both() { let same::Foo::<1, same::N>(same::N) = same::Foo::new(); }
