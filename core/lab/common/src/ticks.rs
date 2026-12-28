//! TRIAL: instructions of this thread in user mode, by the processor's counter; elsewhere than on Linux 0.

#[cfg(target_os = "linux")]
pub fn ticks() -> u64 {
    use perf_event::{Builder, Counter, events::Hardware};
    use std::cell::RefCell;
    thread_local! { static COUNTER: RefCell<Option<Counter>> = const { RefCell::new(None) }; }
    COUNTER.with(|c| {
        let mut c = c.borrow_mut();
        if c.is_none() {
            *c = Builder::new(Hardware::INSTRUCTIONS).build().ok();
            if let Some(c) = &mut *c { let _ = c.enable(); }
        }
        c.as_mut().and_then(|c| c.read().ok()).unwrap_or(0)
    })
}
#[cfg(not(target_os = "linux"))]
pub fn ticks() -> u64 { 0 }
