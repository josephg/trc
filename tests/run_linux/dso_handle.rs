// Every program has a `__dso_handle` of its own, which is not null, also if it is asked for weakly: std runs the destructors of thread locals of `main` only then (1.101).
#![feature(linkage)]
mod weak { extern "C" { #[linkage = "extern_weak"] pub static __dso_handle: *const u8; } }
mod plain { extern "C" { pub static __dso_handle: u8; } }
struct Told;
impl Drop for Told { fn drop(&mut self) { println!("dropped"); } }
thread_local! { static TOLD: Told = Told; }
fn main() {
    TOLD.with(|_| ());
    unsafe { println!("{} {}", weak::__dso_handle.is_null(), weak::__dso_handle == &raw const plain::__dso_handle); }
}
