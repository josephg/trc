// Fns of a library that use an opaque type inside are taken in while bodies are still checked; an opaque type of this crate can get there only through a trait.
//@ a.rs
pub trait Many { fn many(&self) -> impl Iterator<Item = u32>; fn three(&self) -> impl Iterator<Item = u32> { 0..3 } }
#[inline] pub fn total<T: Many>(x: &T) -> u32 { x.many().filter(|x| x % 2 == 1).map(|x| x + 1).sum::<u32>() + x.three().count() as u32 }
#[inline] pub fn odd(n: u32) -> impl Iterator<Item = u32> { (0..n).filter(|x| x % 2 == 1) }
#[inline] pub fn sum(n: u32) -> u32 { odd(n).sum() }
//@ main.rs: a io
use a::Many;
fn early(n: u32) -> u32 { a::total(&S(n)) + a::sum(n) }
struct S(u32); impl Many for S { fn many(&self) -> impl Iterator<Item = u32> { let n = self.0; (0..n).chain(5..n + 6) } }
struct Q; impl Many for Q { fn many(&self) -> impl Iterator<Item = u32> { [1, 2, 3].into_iter() } fn three(&self) -> impl Iterator<Item = u32> { 9..19 } }
fn main() { io::n(early(7) as i64); io::n(a::total(&Q) as i64); io::n(a::odd(9).count() as i64); }
//@ expected
60
16
4
