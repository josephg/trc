// A crate that a program is given and never names is not in it: not the library that it needs, which is nowhere here,
// not its allocator, not its fn that runs before `main`. A macro that nobody calls and what a `cfg` leaves out name
// nothing. One that is named only to be there is, also as `_`.
//@ needs.rs:
#[link(name = "a_library_that_is_nowhere")]
extern "C" { fn nowhere(); }
pub fn call() { unsafe { nowhere() } }
//@ over.rs: needs
pub fn call() { needs::call() }
//@ allocates.rs:
use std::alloc::{GlobalAlloc, Layout};
pub struct None;
unsafe impl GlobalAlloc for None {
    unsafe fn alloc(&self, _: Layout) -> *mut u8 { std::process::exit(42) }
    unsafe fn dealloc(&self, _: *mut u8, _: Layout) {}
}
#[global_allocator]
static NONE: None = None;
//@ begins.rs:
#[cfg(target_os = "linux")]
extern "C" fn begin() { println!("before"); }
#[cfg(target_os = "linux")]
#[used]
#[link_section = ".init_array"]
static BEGIN: extern "C" fn() = begin;
//@ named.rs:
pub fn two() -> u8 { 2 }
#[macro_export]
macro_rules! three { () => { $crate::two() + 1 }; }
//@ through.rs: named
pub use named;
//@ first.rs:
#[no_mangle]
pub fn from_the_first() -> u8 { 4 }
//@ second.rs:
#[no_mangle]
pub fn from_the_second() -> u8 { 5 }
//@ main.rs: over needs allocates begins named through first second
#[allow(unused_macros)]
macro_rules! nobody_calls_it { () => { needs::call(); over::call(); begins::x() }; }
#[cfg(any())]
use allocates::None;
extern crate first as _;
mod inner { #[allow(unused_imports)] use second as _; }
extern "Rust" { fn from_the_first() -> u8; fn from_the_second() -> u8; }
fn main() {
    let v = vec![named::two(), through::named::three!(), unsafe { from_the_first() }, unsafe { from_the_second() }];
    println!("{v:?}");
}
//@ expected
[2, 3, 4, 5]
