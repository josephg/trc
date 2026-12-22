// offset_of!
use std::mem::{offset_of, size_of};
#[repr(C)] struct A { a: u8, b: u32, c: (u8, u16), d: B<u64> }
#[repr(C)] struct B<T> { x: u8, y: T }
#[repr(C)] struct T(u8, u32, [u16; 3]);
union U { p: u8, q: u32 }
type Tup = (((u8, u8), u8), u8);
const OFF: usize = offset_of!(A, b);
static ARR: [u8; offset_of!(A, d)] = [0; offset_of!(A, d)];
trait Off { const O: usize; fn off() -> usize; }
impl<T> Off for B<T> { const O: usize = offset_of!(Self, y); fn off() -> usize { offset_of!(B<T>, y) } }
fn gen<T, U>() -> usize { offset_of!((B<T>, U), 0.y) - offset_of!((B<T>, U), 0) }
macro_rules! off { ($t:ty, $f:ident) => { core::mem::offset_of!($t, $f) }; }
fn main() {
    assert!(OFF == 4 && ARR.len() == offset_of!(A, c) + 4 + 4 && offset_of!(A, c.1) == 8 + offset_of!((u8, u16), 1));
    assert!(offset_of!(A, d.y) == 24 && offset_of!(T, 1) == 4 && offset_of!(T, 2,) == 8 && offset_of!(U, q) == 0 && unsafe { U { q: 1 }.p } == 1);
    assert!(offset_of!(Tup, 0.0.1) < size_of::<Tup>() && offset_of!(Tup, 0. 0.1) == offset_of!(Tup, 0 .0 . 1));
    assert!(<B<u16>>::off() == 2 && B::<u64>::O == 8 && off!(B<u32>, y) == 4);
    let a = A { a: 1, b: 2, c: (3, 4), d: B { x: 5, y: 6 } };
    let p = &a as *const A as *const u8; assert!(unsafe { *(p.add(offset_of!(A, d.y)) as *const u64) } == 6 && a.b == 2 && a.a + a.c.0 + a.d.x == 9 && a.c.1 == 4);
    struct In { x: u8 } assert!(offset_of!(In, x) == 0 && In { x: 1 }.x == 1);
    let _ = T(1, 2, [3; 3]).0;
}
