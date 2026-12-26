//! Errors: `fail` leaves by unwinding, `guard` catches. And whether this thread may look behind opaque types (`show`).
use crate::glob::*;

/// `at`: file and offset, if there is no token at the place.
pub struct CompileError {
    pub tok: u32,
    pub msg: String,
    pub at: Option<(&'static crate::load::File, usize)>,
}
#[cold]
pub fn fail(tok: u32, msg: impl Into<String>) -> ! {
    std::panic::resume_unwind(Box::new(CompileError { tok, msg: msg.into(), at: None }))
}

/// `f()`; what it says of token `from`, or the one before it, is said of `to()`.
pub fn moved<R>(from: u32, to: impl FnOnce() -> u32, f: impl FnOnce() -> R) -> R {
    guard(f).unwrap_or_else(|mut e| {
        if e.tok == from || e.tok + 1 == from {
            e.tok = to();
        }
        std::panic::resume_unwind(Box::new(e))
    })
}
/// Is this the error of a type without a layout, because of its size?
#[cold]
pub fn too_big(msg: &str) -> bool {
    msg.starts_with("values of t") && msg.contains("too big for the target")
        || msg.starts_with("unsupported: `") && msg.ends_with("a type of 2 GiB or more")
}
/// Runs `f`; an error comes back as one.
pub fn guard<R>(f: impl FnOnce() -> R) -> Result<R, CompileError> {
    std::panic::catch_unwind(std::panic::AssertUnwindSafe(f)).map_err(|e| match e.downcast::<CompileError>() {
        Ok(c) => *c,
        Err(e) => {
            let m = e
                .downcast_ref::<String>()
                .cloned()
                .or(e.downcast_ref::<&str>().map(|s| s.to_string()))
                .unwrap_or_default();
            CompileError { tok: 0, msg: format!("internal compiler error: {m}"), at: None }
        }
    })
}

thread_local! {
    /// Does this thread generate code, so that it may know what opaque types are?
    static SHOWN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
thread_local! {
    /// `G::auto` took something for granted that `G::leaked` must look at. What `auto` said yes to provided that this
    /// holds too: only `Fx` knows how the closures of the body it reads are called.
    pub static LEFT: std::cell::RefCell<Vec<(u32, Ty)>> = const { std::cell::RefCell::new(vec![]) };
    pub static GRANTED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}
pub fn shown() -> bool {
    SHOWN.get()
}
pub fn show(on: bool) -> bool {
    SHOWN.replace(on)
}
/// `f()`, for which opaque types are what is behind them if `on`.
pub fn showing<R>(on: bool, f: impl FnOnce() -> R) -> R {
    struct Back(bool);
    impl Drop for Back {
        fn drop(&mut self) {
            show(self.0);
        }
    }
    let _back = Back(show(on || shown()));
    f()
}
