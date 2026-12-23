// Statics and constants with a drop that panics while another value is assigned: the new value gets there all the same.
use std::panic::{catch_unwind, AssertUnwindSafe};
static mut LOG: Vec<i32> = vec![];
struct D(i32, bool); impl Drop for D { fn drop(&mut self) { unsafe { (*(&raw mut LOG)).push(self.0); } if self.1 { panic!("drop {}", self.0) } } }
struct S { a: D, b: [D; 2], o: Option<D>, v: Option<Box<D>> }
static mut M: S = S { a: D(1, true), b: [D(2, false), D(3, true)], o: None, v: None };
const K: D = D(4, true);
fn log() { println!("{:?}", unsafe { std::mem::take(&mut *(&raw mut LOG)) }); }
fn main() {
    unsafe {
        println!("{}", catch_unwind(|| { M.a = D(5, false); }).is_err()); log(); println!("{}", M.a.0);
        println!("{}", catch_unwind(|| { M.b[1] = K; }).is_err()); log(); println!("{}", M.b[1].0);
        println!("{}", catch_unwind(|| { M.b = [D(6, false), D(7, false)]; }).is_err()); log(); println!("{} {}", M.b[0].0, M.b[1].0);
        M.o = Some(D(8, true)); println!("{}", catch_unwind(|| { M.o = None; }).is_err()); log(); println!("{}", M.o.is_none());
        M.v = Some(Box::new(D(9, true))); println!("{}", catch_unwind(|| { let x = D(10, false); M.v = Some(Box::new(D(11, false))); drop(x); }).is_err()); log();
        let mut l = D(12, true); println!("{}", catch_unwind(AssertUnwindSafe(|| { l = K; })).is_err()); log(); l.1 = false;
    }
    log();
}
