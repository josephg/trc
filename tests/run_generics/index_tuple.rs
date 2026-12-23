// `Index` and operators for tuples and trait objects, by impls with types from here.
use std::ops::{Index, IndexMut};
#[derive(Clone, Copy)] struct U0; #[derive(Clone, Copy)] struct U1; trait Named { fn at(&self, i: usize) -> &str; }
macro_rules! t { ($($n:tt $u:ident $o:ident)*) => { $( impl<A, B, C> Index<$u> for (A, B, C) { type Output = $o; #[inline] fn index(&self, _: $u) -> &$o { &self.$n } } impl<A, B, C> IndexMut<$u> for (A, B, C) { fn index_mut(&mut self, _: $u) -> &mut $o { &mut self.$n } } )* } }
t! { 0 U0 A 1 U1 B }
impl Index<usize> for dyn Named { type Output = str; fn index(&self, i: usize) -> &str { self.at(i) } }
struct N(Vec<String>); impl Named for N { fn at(&self, i: usize) -> &str { &self.0[i] } }
// What is on the right of `==` may settle a number of 128 bits.
fn r(d: &mut [u128]) { d[0] = 7; }
fn q(x: &mut u128) { *x = 7; }
fn main() {
    let mut t = ("hello", 5, true); assert_eq!(t[U0], "hello"); assert_eq!(t[U1], 5); println!("{}", t[U0]);
    t[U1] += 3; t[U0] = "bye"; println!("{t:?}"); let p = &mut t; p[U1] = 1; println!("{}", p[U1]);
    let n: Box<dyn Named> = Box::new(N(vec!["a".into(), "b".into()])); println!("{} {}", &n[1], n[0].len());
    let mut dst = [0; 2]; r(&mut dst); assert_eq!([7, 0], dst); println!("{}", dst == [7, 0]);
    let mut z = 0; let y = &mut z; q(y); assert_eq!(7, z);
}
