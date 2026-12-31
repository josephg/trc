//! What the tables ask of the compiler that has them: whether several threads are at work, whether the process is one
//! for a project, and what to do when a table is full.
use std::sync::atomic::{AtomicBool, Ordering::Relaxed};
use std::sync::OnceLock;

thread_local!(static AMONG: std::cell::Cell<u32> = const { std::cell::Cell::new(0) });
/// Does this thread work on something that others may be working on, too? Also if it is the only one this time.
#[inline]
pub fn is_among() -> bool {
    AMONG.get() != 0
}
/// Does `f` as one of several threads would.
#[inline]
pub fn among<R>(f: impl FnOnce() -> R) -> R {
    struct Leave;
    impl Drop for Leave {
        fn drop(&mut self) {
            AMONG.set(AMONG.get() - 1);
        }
    }
    AMONG.set(AMONG.get() + 1);
    let _leave = Leave;
    f()
}

static IN_PROJECT: AtomicBool = AtomicBool::new(false);
#[inline]
pub fn in_project() -> bool {
    IN_PROJECT.load(Relaxed)
}
pub fn set_in_project(is: bool) {
    IN_PROJECT.store(is, Relaxed)
}

/// Gets what is full, and whether that is a table of the whole process.
pub type Full = fn(&'static str, bool) -> !;
static FULL: OnceLock<Full> = OnceLock::new();
/// Says what is to be done when a table is full. Without that it is a panic.
pub fn when_full(then: Full) {
    let _ = FULL.set(then);
}
#[cold]
#[inline(never)]
pub fn is_full(what: &'static str, of_process: bool) -> ! {
    match FULL.get() {
        Some(then) => then(what, of_process),
        None => panic!("{what}"),
    }
}
