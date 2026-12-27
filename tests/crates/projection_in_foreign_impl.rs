//@ foreign.rs
pub trait Two<A, B> { fn two(&self, a: A, b: B) -> u32; }
pub trait Three<A, B, C> { fn three(&self, a: A, b: B, c: C) -> u32; }
//@ main.rs: foreign
// An associated type that may be a parameter in front of the first type of this crate, for a trait of another crate: a warning.
use foreign::{Three, Two};
trait Same { type Output; }
impl<T> Same for T { type Output = T; }
struct Local;
impl<T: Into<u32>> Three<<T as Same>::Output, Local, T> for Option<T> {
    fn three(&self, a: T, _: Local, c: T) -> u32 { a.into() + c.into() }
}
impl<'a, T: Into<u32>> Three<Vec<Vec<u8>>, &'a <T as Same>::Output, (Local, T)> for Box<Local> {
    fn three(&self, a: Vec<Vec<u8>>, _: &'a T, c: (Local, T)) -> u32 { a.len() as u32 + c.1.into() }
}
impl<T: Into<u32>> Two<Local, T> for <T as Same>::Output { fn two(&self, _: Local, b: T) -> u32 { b.into() } }
fn main() {
    println!("{} {}", None.three(1u8, Local, 2u8), 3u16.two(Local, 4u16));
    println!("{}", Box::new(Local).three(vec![vec![]], &5u8, (Local, 6u8)));
}
//@ expected
3 4
7
