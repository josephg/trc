//@ lib1.rs
// A constant that only a declaration asks for, and that lies in memory: its value is worked out when the image is
// written, and whoever stands on that has to find it.
pub struct Pair {
    pub count: usize,
    pub all: [usize; 4],
}
pub const PAIR: Pair = Pair { count: 3, all: [1, 2, 3, 4] };
pub const OTHER: &Pair = &Pair { count: 2, all: [5, 6, 7, 8] };
pub struct Row<const N: usize = { PAIR.count }>(pub [u8; N]);
pub trait Fills {
    type With: AsRef<[u8]>;
    fn fill(with: [u8; OTHER.count]) -> Self::With;
}
impl Fills for u8 {
    type With = [u8; PAIR.count + OTHER.count];
    fn fill(with: [u8; OTHER.count]) -> Self::With {
        [with[0], with[1], 0, 0, 0]
    }
}
pub fn sum<T>(_: T) -> usize {
    PAIR.all.iter().chain(&OTHER.all).sum()
}
//@ main.rs: lib1
use lib1::*;
fn main() {
    let row: Row = Row([1; 3]);
    println!("{} {:?} {}", row.0.len(), u8::fill([7, 8]), sum(0));
}
//@ expected
3 [7, 8, 0, 0, 0] 36
