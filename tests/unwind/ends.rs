// flags: -C panic=unwind
// Nothing comes behind the panic, so what is dropped, and what that calls, is only reached on the way up.
use std::panic::{catch_unwind, AssertUnwindSafe};
extern "C" { fn putchar(c: i32) -> i32; }
struct D(u8);
impl Drop for D { fn drop(&mut self) { println!("d{}", self.0); } }
struct E(u8);
impl Drop for E { fn drop(&mut self) { unsafe { putchar(self.0 as i32); putchar(10); } } }
struct Once(u32);
impl Drop for Once { fn drop(&mut self) { let v: Vec<String> = (0..self.0).map(|i| i.to_string()).collect(); eprintln!("{}", v.join(",")); } }
fn no() -> ! { let _d = D(20); panic!("no") }
fn a() { let _b = D(1); panic!("first"); }
fn b() -> u8 { let _b = (D(2), E(65)); None.unwrap() }
fn c(_p: D) { let _b = D(4); unreachable!() }
fn d(p: D) -> D { let _b = D(6); loop { if p.0 == 5 { panic!("in a loop") } } }
fn e(i: usize) -> u8 { let _b = D(7); let _v = vec![D(8), D(9)]; [1u8, 2][i] }
fn f(_x: Box<D>) { let _b = Once(3); no() }
fn g() -> ! { let _s = String::from("s"); let _c = D(10); let f = move || -> ! { let _d = &_c; todo!() }; f() }
fn h(o: Option<D>) { match o { Some(ref x) if x.0 == 1 => {} Some(_y) => { let _z = D(12); panic!("arm") } None => no() } }
fn i(z: u32) -> u32 { let _b = D(13); 1 / z }
fn j() { let _b = [D(14), D(15)]; Err::<(), _>("e").unwrap() }
fn k<T>(_t: T) -> ! { let _b = D(16); std::panic::resume_unwind(Box::new(1)) }
fn l() { let (_x, D(ref _y)) = (D(17), D(18)); let (_p, ref _q) = { let _t = D(21); (D(19), D(22)) }; panic!("ref") }
fn go<R>(f: impl FnOnce() -> R) { println!("{}", catch_unwind(AssertUnwindSafe(f)).is_err()); }
fn main() {
    go(a); go(b); go(|| c(D(3))); go(|| d(D(5))); go(|| e(2)); go(|| f(Box::new(D(11)))); go(|| -> () { g() }); go(|| h(Some(D(11)))); go(|| h(None)); go(|| i(0)); go(j); go(|| -> () { k(D(30)) }); go(|| -> () { k((D(31), vec![E(66)])) }); go(l);
    go(|| { let _b = D(40); panic!("closure") }); go(|| { let _b = D(41); loop { no(); } }); go(|| { let _b = D(42); assert!(false) }); go(|| { let _b = D(43); assert_eq!(1, 2) }); go(|| { let _b = D(44); [0u8; 2][{ let _c = D(45); 2usize.max(3) }] });
    let _last = D(50);
    let _l = E(67);
    panic!("main")
}
