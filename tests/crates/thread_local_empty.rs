//@ a.rs
// A `#[thread_local]` static without size may be at the address of the next one, which has a copy of its own. Found by cratefuzz.
#![feature(thread_local)]
use std::cell::{Cell, RefCell};
#[thread_local] pub static A: Cell<u32> = Cell::new(7);
#[thread_local] pub static mut B: [u64; 5] = [1, 2, 3, 4, 5];
#[thread_local] pub static C: RefCell<Vec<String>> = RefCell::new(Vec::new());
#[repr(align(64))] pub struct Wide(pub Cell<u8>);
#[thread_local] pub static D: Wide = Wide(Cell::new(9));
pub mod m { #[thread_local] pub static E: &str = "text"; }
#[thread_local] pub static U: () = ();
#[inline] pub fn bump() -> u32 { A.set(A.get() + 1); A.get() }
#[inline] pub fn all(n: u64) -> String {
    #[thread_local] static INNER: Cell<i8> = Cell::new(-1);
    INNER.set(INNER.get() - 1);
    unsafe { B[2] += n; let b = &raw mut B; (*b)[0] *= 2; }
    C.borrow_mut().push(format!("{n}"));
    D.0.set(D.0.get() + 1);
    let () = U;
    format!("{} {} {:?} {:?} {} {} {} {}", bump(), bump(), unsafe { B }, C.borrow(), D.0.get(), &raw const D as usize % 16, m::E, INNER.get())
}
//@ main.rs: a
fn main() { println!("{}", a::all(10)); println!("{}", a::all(20)); }
//@ expected
8 9 [2, 2, 13, 4, 5] ["10"] 10 0 text -2
10 11 [4, 2, 33, 4, 5] ["10", "20"] 11 0 text -3
