#![deny(missing_abi, missing_unsafe_on_extern, unsafe_attr_outside_unsafe)]
#![allow(dead_code)]
extern fn no_abi() {} //~ ERROR `extern` declarations without an explicit ABI are deprecated
extern "C" fn with_abi() {}
type Pointer = extern fn(); //~ ERROR `extern` declarations without an explicit ABI are deprecated
extern "C" { fn first(); } //~ ERROR extern blocks should be unsafe
unsafe extern "C" { fn second(); }
#[no_mangle] //~ ERROR unsafe attribute used without unsafe
fn third() {}
#[unsafe(no_mangle)]
fn fourth() {}
fn main() {}
