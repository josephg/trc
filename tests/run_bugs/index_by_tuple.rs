// A tuple between brackets.
use std::ops::{Bound::{self, *}, Index};
struct G([u8; 6]);
impl Index<(usize, usize)> for G { type Output = u8; fn index(&self, (x, y): (usize, usize)) -> &u8 { &self.0[y * 3 + x] } }
macro_rules! at { ($a:expr, $g:expr) => { $a[$g] }; }
fn main() {
    let mut a = [0, 1, 2, 3];
    println!("{:?} {:?}", &a[(Included(1), Excluded(3))], &at!(a, (Bound::Included(2), Bound::<usize>::Unbounded)));
    a[(Excluded(1), Unbounded)].fill(9);
    let g = G([1, 2, 3, 4, 5, 6]);
    println!("{a:?} {} {} {}", g[(1, 1)], at!(g, (2, 0)), a[(1)] + a[(1 + 1)]);
}
