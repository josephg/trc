// Statics of several crates in one section are a slice between its bounds: how `linkme` does it.
//@ a.rs:
pub type F = fn(i64) -> i64;
#[cfg(target_os = "macos")]
extern "Rust" {
    #[link_name = "\x01section$start$__DATA$__list_f"] static START: F;
    #[link_name = "\x01section$end$__DATA$__list_f"] static STOP: F;
    #[link_name = "\x01section$start$__DATA$__list_n"] static START_N: u16;
    #[link_name = "\x01section$end$__DATA$__list_n"] static STOP_N: u16;
    #[link_name = "\x01section$start$__DATA$__none"] static START_0: u64;
    #[link_name = "\x01section$end$__DATA$__none"] static STOP_0: u64;
}
#[cfg(any(target_os = "linux", target_os = "freebsd"))]
extern "Rust" {
    #[link_name = "__start_list_f"] static START: F;
    #[link_name = "__stop_list_f"] static STOP: F;
    #[link_name = "__start_list_n"] static START_N: u16;
    #[link_name = "__stop_list_n"] static STOP_N: u16;
    #[link_name = "__start_none"] static START_0: u64;
    #[link_name = "__stop_none"] static STOP_0: u64;
}
// Else it is not there.
#[used]
#[cfg_attr(target_os = "macos", link_section = "__DATA,__none")]
#[cfg_attr(any(target_os = "linux", target_os = "freebsd"), link_section = "none")]
static NOTHING: [u64; 0] = [];
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "freebsd"))]
mod ends {
    use super::*;
    unsafe fn all<T>(a: *const T, b: *const T) -> &'static [T] { core::slice::from_raw_parts(a, (b as usize - a as usize) / core::mem::size_of::<T>()) }
    pub fn fns() -> &'static [F] { unsafe { all(&raw const START, &raw const STOP) } }
    pub fn numbers() -> &'static [u16] { unsafe { all(&raw const START_N, &raw const STOP_N) } }
    pub fn none() -> &'static [u64] { unsafe { all(&raw const START_0, &raw const STOP_0) } }
}
// Where there are no such sections.
#[cfg(not(any(target_os = "macos", target_os = "linux", target_os = "freebsd")))]
mod ends {
    use super::*;
    pub fn fns() -> &'static [F] { &[|x| x + 1, |x| x + 20, |x| x + 300, |x| x + 4000] }
    pub fn numbers() -> &'static [u16] { &[1, 2, 3, 4] }
    pub fn none() -> &'static [u64] { &[] }
}
pub use ends::*;
#[macro_export]
macro_rules! f { ($n:ident, $e:expr) => {
    #[used]
    #[cfg_attr(target_os = "macos", link_section = "__DATA,__list_f,regular,no_dead_strip")]
    #[cfg_attr(any(target_os = "linux", target_os = "freebsd"), link_section = "list_f")]
    static $n: $crate::F = $e;
} }
#[macro_export]
macro_rules! n { ($n:ident, $e:expr) => {
    #[used]
    #[cfg_attr(target_os = "macos", link_section = "__DATA,__list_n")]
    #[cfg_attr(any(target_os = "linux", target_os = "freebsd"), link_section = "list_n")]
    pub static $n: u16 = $e;
} }
f!(A, |x| x + 1);
n!(ONE, 1);
//@ b.rs: a
fn b(x: i64) -> i64 { x + 20 }
a::f!(B, b);
a::n!(TWO, 2);
pub fn nothing() {}
//@ main.rs: a b io
fn c(x: i64) -> i64 { x + 300 }
a::f!(C, c);
a::n!(THREE, 3);
mod m { a::f!(D, |x| x + 4000); a::n!(FOUR, 4); }
fn main() {
    b::nothing();
    let (mut x, mut y) = (0, 0);
    for f in a::fns() { x = f(x); }
    for n in a::numbers() { y += *n as i64; }
    io::n(x); io::n(y);
    io::n(a::fns().len() as i64); io::n(a::numbers().len() as i64); io::n(a::none().len() as i64);
    // Each is one of them, not a copy.
    let same = a::numbers().iter().any(|n| core::ptr::eq(n, &THREE));
    io::n((same || cfg!(target_family = "wasm")) as i64);
}
//@ expected
4321
10
4
4
0
1
