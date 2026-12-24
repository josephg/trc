// The drop of one field panics: those behind it are dropped all the same, once each and in order. Also for very many fields.
use std::cell::{Cell, RefCell};
use std::panic::{catch_unwind, AssertUnwindSafe};
thread_local! { static BAD: Cell<u8> = const { Cell::new(0) }; static SEEN: RefCell<Vec<u8>> = const { RefCell::new(vec![]) }; }
struct Loud(u8);
impl Drop for Loud {
    fn drop(&mut self) {
        SEEN.with(|s| s.borrow_mut().push(self.0));
        if BAD.with(|b| b.get()) == self.0 { panic!("{}", self.0); }
    }
}
struct Inner { a: Loud, n: u32, b: Loud }
struct Outer { a: Loud, plain: u64, i: Inner, t: (Loud, String, Loud), z: Loud }
impl Drop for Outer { fn drop(&mut self) { SEEN.with(|s| s.borrow_mut().push(100)); if BAD.with(|b| b.get()) == 100 { panic!("own"); } } }
enum Either { Few(Loud), Many { x: Loud, y: Loud, z: Loud } }
fn outer() -> Outer { Outer { a: Loud(1), plain: 5, i: Inner { a: Loud(2), n: 6, b: Loud(3) }, t: (Loud(4), "text".into(), Loud(5)), z: Loud(6) } }
fn show(what: &str, bad: u8, f: impl FnOnce()) {
    BAD.with(|b| b.set(bad));
    let ended = catch_unwind(AssertUnwindSafe(f)).is_ok();
    println!("{what} {bad}: {ended} {:?}", SEEN.with(|s| std::mem::take(&mut *s.borrow_mut())));
}
macro_rules! tuple { ([$([$t:tt])*]) => { fn many(_: Option<($(tuple!(@ $t),)*)>) {} }; ([$($t:tt)*] # $($h:tt)*) => { tuple!([$($t)* $($t)*] $($h)*); }; (@ $t:tt) => { String }; }
tuple!([[_]] # # # # # # # # # # #);
fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    for bad in [0, 1, 2, 3, 4, 5, 6, 100] {
        show("struct", bad, || { let o = outer(); assert_eq!(o.plain + o.i.n as u64 + o.t.1.len() as u64, 15); });
        show("moved", bad, || drop((outer(), Loud(7))));
    }
    for bad in 0..5 {
        show("few", bad, || { let _e = Either::Few(Loud(1)); });
        show("many", bad, || { let _e = Either::Many { x: Loud(1), y: Loud(2), z: Loud(3) }; });
        show("list", bad, || { let _l = [Loud(1), Loud(2), Loud(3)]; });
        show("boxed", bad, || { let _l: Box<dyn std::any::Any> = Box::new((Loud(1), Loud(2), 0, Loud(3))); });
    }
    many(None);
}
