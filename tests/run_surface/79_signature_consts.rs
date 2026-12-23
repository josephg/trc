// Lengths of arrays in signatures that call methods and fns, whose own signatures come later, or have such lengths too.
struct S; struct Z;
const fn a(s: &S) -> [u8; S.n()] { let _ = s; [1; 3] }
const fn b() -> [u8; m(2)] { [1; 4] }
fn c() -> [u8; S::k(1u8)] { [1; 1] }
fn d(_: [u8; 5u8.count_ones() as usize + Z.t()]) -> usize { 2 }
trait T { fn e(&self, _: [u8; Z.t() + S.n()]) -> [u16; m(4)] { [7; 8] } } impl T for S {}
impl Z { const fn t(self) -> usize { a(&S).len() - 3 + b().len() - 4 } }
impl S { const fn n(self) -> usize { 3 } const fn k(x: u8) -> usize { x as usize } const fn w(&self, l: [u8; Z.t() + 2]) -> [u8; S.n()] { [l[0], l[1], 9] } }
const fn m(x: usize) -> usize { x * 2 }
const W: [u8; 3] = S.w([5, 6]);
fn main() { println!("{} {} {}", a(&S).len(), b().len(), c().len()); assert!(d([0; 2]) == 2 && S.e([0; 3]).len() == 8 && W == [5, 6, 9]); }
