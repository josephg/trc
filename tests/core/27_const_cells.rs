// A const with a cell in it is a new value at each use, also behind `&`. Prints what rustc prints.
use std::cell::Cell; use std::sync::atomic::{AtomicUsize, Ordering::*};
extern "C" { fn putchar(c: i32) -> i32; }
fn p(x: usize) { unsafe { putchar(48 + x as i32); putchar(10); } }
const C: Cell<usize> = Cell::new(3);
const A: AtomicUsize = AtomicUsize::new(0);
struct S { a: Cell<usize>, b: usize } const T: S = S { a: Cell::new(1), b: 5 };
const O: Option<Cell<usize>> = None;
const ARR: [Cell<usize>; 2] = [const { Cell::new(4) }; 2];
trait H { const K: Cell<usize>; fn go(&self) { Self::K.set(9); p(Self::K.get()); } } struct X; impl H for X { const K: Cell<usize> = Cell::new(2); }
fn main() {
    C.set(5); p(C.get());
    p(A.fetch_add(1, SeqCst)); p(A.fetch_add(1, SeqCst));
    T.a.set(7); p(T.a.get()); p(T.b);
    ARR[1].set(6); p(ARR[1].get());
    let r = &C; r.set(8); p(r.get()); p(C.get());
    X.go(); X.go();
    for _ in 0..3 { let c = &A; c.fetch_add(1, SeqCst); p(c.load(SeqCst)); }
    if let Some(c) = &O { c.set(1); }
}
