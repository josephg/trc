// `thread_local!` with and without `const`, in and out of bodies, and what is dropped when a thread ends.
use std::cell::{Cell, RefCell};
struct Loud(&'static str);
impl Drop for Loud { fn drop(&mut self) { println!("drop {}", self.0); } }
thread_local! { static NEXT: Cell<u32> = const { Cell::new(1) }; pub static LIST: RefCell<Vec<u32>> = RefCell::new(vec![7]) }
thread_local!(static LOUD: Loud = Loud("of a thread"));
fn next() -> u32 { thread_local! { static N: Cell<u32> = Cell::new(10); } N.set(N.get() + 1); N.get() }
fn main() {
    NEXT.set(5);
    LIST.with_borrow_mut(|l| l.push(next() + NEXT.get()));
    println!("{} {:?} {}", NEXT.get(), LIST.with_borrow(|l| l.clone()), next());
    if cfg!(target_family = "wasm") { return; } // no threads there
    std::thread::spawn(|| { LOUD.with(|l| println!("see {}", l.0)); println!("{} {:?} {}", NEXT.get(), LIST.take(), next()); }).join().unwrap();
    println!("{} {:?} {}", NEXT.get(), LIST.take(), next());
}
