// A static, a field of one and an element get their new value even if dropping the old one panics.
#![allow(static_mut_refs)]
use std::panic::{catch_unwind, AssertUnwindSafe};
struct D(u32, bool); impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); if self.1 { panic!("{}", self.0) } } }
static mut O: Option<D> = None; static mut P: (u8, Option<D>, [Option<D>; 2]) = (1, None, [None, None]); static mut B: Option<Box<D>> = None;
const E: Option<D> = None;
fn t(f: impl FnOnce()) { println!("{}", catch_unwind(AssertUnwindSafe(f)).is_ok()); }
fn n(o: &Option<D>) -> u32 { o.as_ref().map_or(0, |d| d.0) }
fn all() { unsafe { println!("{} {} {} {} {}", n(&O), n(&P.1), n(&P.2[0]), n(&P.2[1]), B.as_ref().map_or(0, |b| b.0)); } }
fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    unsafe {
        O = Some(D(1, true)); P.1 = Some(D(2, true)); P.2 = [Some(D(3, false)), Some(D(4, true))]; B = Some(Box::new(D(5, true))); all();
        t(|| O = Some(D(11, true))); all();
        t(|| P.1 = Some(D(12, false))); all();
        t(|| P.2[1] = Some(D(14, true))); all();
        t(|| P.2 = [None, Some(D(24, true))]); all();
        t(|| B = Some(Box::new(D(15, false)))); all();
        t(|| O = E); all();
        t(|| { let d = D(6, false); let i = d.0 as usize - 5; P.2[i] = None; println!("not here"); }); all();
        t(|| { O = Some(D(7, true)); O = None; }); all();
        t(|| { P = (2, E, [E, E]); }); all();
    }
    // Arrays that are data of the program.
    t(|| { let mut a = [D(3, false), D(4, true)]; a = [D(1, false), D(2, false)]; println!("not here {}", a[0].0); });
    t(|| { let _a = [D(5, false), D(6, false)]; let b = [D(7, true), D(8, false)]; drop(b); });
    let mut a = [Some(D(9, false)), Some(D(10, true))]; t(|| a = [None, Some(D(20, false))]); println!("{} {}", n(&a[0]), n(&a[1]));
}
