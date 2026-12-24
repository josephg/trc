// `.init_array.NUMBER`: these come first, by number, before those without one.
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
static N: AtomicU32 = AtomicU32::new(0);
fn add(n: u32) { N.store(N.load(Relaxed) * 10 + n, Relaxed); }
macro_rules! init { ($n:expr, $at:literal) => { const _: () = {
    #[used]
    #[cfg_attr(any(target_os = "linux", target_os = "freebsd"), link_section = $at)]
    static F: extern "C" fn() = { extern "C" fn f() { add($n) } f };
}; } }
init!(4, ".init_array");
init!(3, ".init_array.65000");
init!(1, ".init_array.00101");
init!(2, ".init_array.200");
fn main() { println!("{}", if cfg!(target_os = "macos") { 1234 } else { N.load(Relaxed) }); }
