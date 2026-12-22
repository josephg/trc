// Large constants with cells and addresses; addresses that are written in any order, over each other and over by numbers.
use std::cell::Cell;
extern "C" { fn putchar(c: i32) -> i32; }
fn p(x: usize) { unsafe { let mut d = 1; while x / d > 9 { d *= 10; } while d > 0 { putchar(48 + (x / d % 10) as i32); d /= 10; } putchar(10); } }
struct S<T: 'static>(T); unsafe impl<T> Sync for S<T> {}
const A: [Option<Cell<u8>>; 1 << 18] = [const { None::<Cell<u8>> }; 1 << 18];
static X: S<&[Option<Cell<u8>>]> = S(&A);
static Y: S<[&Option<Cell<u8>>; 50000]> = S([&None; 50000]);
const E: &[&i32] = &[&1; 50000];
const M: [Option<Cell<u32>>; 1000] = { let mut a = [const { None::<Cell<u32>> }; 1000]; a[999] = Some(Cell::new(5)); a };
static N: [u8; 7] = [1, 2, 3, 4, 5, 6, 7];
const F: [&u8; 6] = { let mut a = [&N[0]; 6]; let mut i = 6; while i > 0 { i -= 1; a[i] = &N[6 - i]; } a[3] = &N[0]; a[0] = a[5]; a[5] = &9; let t = a[1]; a[1] = a[4]; a[4] = t; a };
const Z: *const u8 = 77 as *const u8;
const G: [*const u8; 4] = { let mut a = [&N[1] as *const u8, &N[2], &N[3], &N[4]]; a[2] = Z; a[0] = Z; a[0] = &N[6]; a[1] = Z; a };
fn main() {
    p(X.0.len()); p(X.0.iter().filter(|x| x.is_none()).count()); p(Y.0.iter().filter(|x| x.is_none()).count()); p(E.iter().map(|x| **x as usize).sum());
    let m = M; p(m.iter().filter(|x| x.is_some()).count()); p(m[999].as_ref().unwrap().get() as usize);
    for x in F { p(*x as usize); }
    unsafe { p(*G[0] as usize); p(G[1] as usize); p(G[2] as usize); p(*G[3] as usize); }
}
