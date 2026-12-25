// Destructors of thread locals run once each and in the order of rustc, at the end of a thread and of `main`, and may still use those that have none.
use std::cell::{Cell, RefCell};
struct Told(&'static str);
impl Drop for Told {
    fn drop(&mut self) {
        let late = LATE.try_with(|_| ()).is_ok();
        let gone = FIRST.try_with(|_| ()).is_err();
        println!("drop {} late {late} first gone {gone} count {:?}", self.0, COUNT.try_with(|c| { c.set(c.get() + 1); c.get() }));
    }
}
thread_local! {
    static COUNT: Cell<u32> = const { Cell::new(0) };
    static FIRST: Told = Told("first");
    static SECOND: RefCell<Option<Told>> = RefCell::new(None);
    static LATE: Told = Told("late");
}
fn use_all(who: &str) {
    println!("{who}");
    FIRST.with(|_| ());
    SECOND.with(|s| *s.borrow_mut() = Some(Told("second")));
}
fn main() {
    #[cfg(not(target_family = "wasm"))]
    {
        std::thread::spawn(|| use_all("thread")).join().unwrap();
        std::thread::scope(|s| s.spawn(|| use_all("scoped")).join().unwrap());
    }
    // There nothing runs them at the end of the program.
    #[cfg(not(target_os = "freebsd"))]
    use_all("main");
}
