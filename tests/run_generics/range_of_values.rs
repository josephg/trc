// The start of a range that is made in place.
use core::ops::{Range, RangeFrom, RangeInclusive};
#[derive(PartialEq, Clone)] struct P(i32, u8);
struct D<'a>(&'a core::cell::Cell<u32>, u32); impl Drop for D<'_> { fn drop(&mut self) { self.0.set(self.0.get() * 10 + self.1); } }
macro_rules! p { ($e:expr) => { P($e, 0) } }
fn f(a: i32) -> Range<P> { P(a, 1)..P(a + 1, 2) }
fn g(b: bool) -> RangeInclusive<P> { let r = (if b { P(1, 1) } else { P(2, 2) })..=P(3, 3); r }
struct S { r: Range<P>, f: RangeFrom<[u16; 3]> }
fn main() {
    let y = P(3, 7)..P(4, 8); assert!(y.start.0 == 3 && y.start.1 == 7 && y.end.0 == 4 && y.end.1 == 8 && y == (P(3, 7)..P(4, 8)));
    let x = [1]..[2]; assert!(x == ([1]..[2]) && x != ([2]..[2]));
    assert!(f(5) == (P(5, 1)..P(6, 2)) && g(false).start().1 == 2 && g(true) == (P(1, 1)..=P(3, 3)));
    let s = S { r: p!(1)..p!(2), f: [1, 2, 3].. }; assert!(s.r.start.0 == 1 && s.r.end.0 == 2 && s.f.start[2] == 3);
    let mut z = P(0, 0)..P(0, 0); z = P(1, 1)..z.end; assert!(z.start.1 == 1);
    let c = core::cell::Cell::new(0); { let d = D(&c, 1)..D(&c, 2); assert!(c.get() == 0 && d.start.1 == 1); let _e = (D(&c, 3), 1)..(D(&c, 4), 2); } assert!(c.get() == 3412);
}
