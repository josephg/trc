// `#[thread_local]`: each thread has its own copy of the static.
#![feature(thread_local)]
use std::cell::{Cell, RefCell};
#[thread_local] static A: Cell<u32> = Cell::new(7);
#[thread_local] static mut B: [u64; 5] = [1, 2, 3, 4, 5];
#[thread_local] static C: RefCell<Vec<String>> = RefCell::new(Vec::new());
#[repr(align(64))] struct Wide(Cell<u8>);
#[thread_local] static D: Wide = Wide(Cell::new(9));
mod m { #[thread_local] pub static E: &str = "text"; }
#[thread_local] static U: () = ();
fn bump() -> u32 { A.set(A.get() + 1); A.get() }
fn all(n: u64) -> String {
    #[thread_local] static INNER: Cell<i8> = Cell::new(-1);
    INNER.set(INNER.get() - 1);
    unsafe { B[2] += n; let b = &raw mut B; (*b)[0] *= 2; }
    C.borrow_mut().push(format!("{n}"));
    D.0.set(D.0.get() + 1);
    let () = U;
    format!("{} {} {:?} {:?} {} {} {} {}", bump(), bump(), unsafe { B }, C.borrow(), D.0.get(), &raw const D as usize % 16, m::E, INNER.get())
}
fn main() {
    println!("{}", all(10));
    println!("{}", all(20));
    #[cfg(not(target_family = "wasm"))]
    {
        let here = &A as *const _ as usize;
        let there = std::thread::spawn(move || { println!("{}", all(100)); &A as *const _ as usize }).join().unwrap();
        println!("{}", here == there);
        let l: Vec<_> = (0..8).map(|i| std::thread::spawn(move || { for _ in 0..1000 { bump(); } (i, A.get(), all(i)) })).collect();
        for t in l { println!("{:?}", t.join().unwrap()); }
    }
    println!("{}", all(30));
}
