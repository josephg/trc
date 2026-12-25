//! `extern crate` that does nothing.
#![deny(unused_extern_crates)]
extern crate core; //~ ERROR unused extern crate
extern crate core as named;
extern crate core as idle; //~ ERROR unused extern crate
extern crate core as _silent;
extern crate alloc;
pub(crate) extern crate alloc as seen;
mod m {
    extern crate alloc; //~ ERROR unused extern crate
    pub extern crate alloc as other;
    pub fn f() -> crate::seen::string::String { crate::seen::string::String::new() }
}
fn main() {
    let _: Option<alloc::string::String> = None;
    let _ = named::mem::size_of::<u8>();
    let _ = core::mem::size_of::<u8>();
    m::f();
}
