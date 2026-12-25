// flags: -g
// The macros that panic without a text: each has an fn of core of its own in the backtrace, since 1.101.
use std::{backtrace::Backtrace, hint::black_box as b, panic::catch_unwind};
fn show() {
    let all = Backtrace::force_capture().to_string();
    for l in all.lines() {
        if let Some(at) = l.find("core::panicking::").or(l.find("core/src/panicking.rs")) { println!("{}", &l[at..]); }
    }
}
fn main() {
    if cfg!(target_family = "wasm") { return; }
    std::panic::set_hook(Box::new(|_| show()));
    let _ = catch_unwind(|| if b(true) { panic!() });
    let _ = catch_unwind(|| if b(true) { unreachable!() });
    let _ = catch_unwind(|| if b(true) { todo!() });
    let _ = catch_unwind(|| if b(true) { unimplemented!() });
    let _ = catch_unwind(|| assert!(b(false)));
}
