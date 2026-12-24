// The bounds of an impl that is only tried leave nothing behind that waits for them (smallvec).
//@ sv.rs:
pub unsafe trait Array { type Item; }
unsafe impl<T, const N: usize> Array for [T; N] { type Item = T; }
pub struct Sv<A: Array> { d: Vec<A::Item> }
impl<A: Array> Sv<A> {
    pub fn new() -> Self { Sv { d: Vec::new() } }
    pub fn len(&self) -> usize { self.d.len() }
}
pub trait Other<T> { fn extend_from_slice(&mut self, o: &[T]); }
impl<T: Clone> Other<T> for Vec<T> { fn extend_from_slice(&mut self, o: &[T]) { Vec::extend_from_slice(self, o) } }
impl<A: Array> Other<A::Item> for Sv<A> where A::Item: Copy { fn extend_from_slice(&mut self, o: &[A::Item]) { Sv::extend_from_slice(self, o) } }
impl<A: Array> Sv<A> where A::Item: Copy {
    pub fn extend_from_slice(&mut self, s: &[A::Item]) { self.d.extend_from_slice(s) }
}
//@ main.rs: sv
use sv::Sv;
struct Sm(Sv<[u8; 16]>);
fn f(s: &[u8]) -> Sm { let mut b = Sv::new(); b.extend_from_slice(s); Sm(b) }
fn main() { println!("{}", f(b"abc").0.len()); }
//@ expected
3
