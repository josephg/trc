// Fns that run before `main`, also those of a library whose names nobody can see.
//@ a.rs:
use std::sync::atomic::{AtomicU32, Ordering::Relaxed};
static N: AtomicU32 = AtomicU32::new(0);
pub fn add(n: u32) { N.fetch_add(n, Relaxed); }
pub fn sum() -> u32 { N.load(Relaxed) }
// Where there is no such section.
pub const NONE: bool = !cfg!(any(target_os = "macos", target_os = "linux", target_os = "freebsd"));
#[macro_export]
macro_rules! submit { ($n:expr) => { const _: () = {
    #[used]
    #[cfg_attr(target_os = "macos", link_section = "__DATA,__mod_init_func")]
    #[cfg_attr(any(target_os = "linux", target_os = "freebsd"), link_section = ".init_array")]
    static F: extern "C" fn() = { extern "C" fn f() { $crate::add($n) } f };
}; } }
submit!(1);
mod inner { fn hidden() { crate::submit!(10); } }
//@ b.rs: a
a::submit!(100);
pub fn b() {}
//@ main.rs: a b io
a::submit!(1000);
fn main() {
    b::b();
    if a::NONE { a::add(1111); }
    io::n(a::sum() as i64);
}
//@ expected
1111
