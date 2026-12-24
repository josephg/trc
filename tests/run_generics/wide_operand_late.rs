// A literal of 128 bits, known to be so late, as an operand that a method gets by its address: also the upper half is set where pointers have 32 bits.
use std::ops::Add;
#[derive(Clone, Copy, Debug, PartialEq)] struct I(i128);
impl I { const ONE: I = I(1); }
impl Add<I> for i128 { type Output = I; #[inline(never)] fn add(self, o: I) -> I { I(self + o.0) } }
impl Add<&I> for i128 { type Output = I; #[inline(never)] fn add(self, o: &I) -> I { I(self + o.0) } }
#[inline(never)] fn waste() { std::hint::black_box([!0u64; 200]); }
fn main() { waste(); let a = 1 + I::ONE; waste(); println!("{a:?} {:?}", 3 + &I::ONE); }
