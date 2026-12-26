// Found as in rustc 1.101, but for the alias `U`, which nothing uses.
#![allow(dead_code)]
#[deprecated] const fn old() -> usize { 3 }
#[deprecated] const OLD: usize = 3;
trait Contiguous { const MIN: Self; }
macro_rules! imp { ($($t:ident)*) => { $(impl Contiguous for $t { const MIN: $t = $t::min_value(); })* } }
imp!(u8 u16);
const A: usize = old() + OLD;
static B: u32 = u32::max_value();
type T = [u8; old()];
type U = [u8; { OLD }];
enum E { X = old() as isize, Y = 5 }
fn f(x: usize) -> bool { matches!(x, OLD) || const { old() == 2 } || [0u8; old()].len() == 3 }
pub fn main() { const C: u8 = u8::max_value(); println!("{} {}", C, f(A)); }
