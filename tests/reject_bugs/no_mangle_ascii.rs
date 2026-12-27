#![allow(dead_code)]
#[no_mangle]
pub fn řųśť() {} //~ ERROR `#[no_mangle]` requires ASCII identifier
#[export_name = "řų"]
pub fn named() {}
#[no_mangle]
pub extern "C" fn right() {}
fn řř() {}
fn main() {
    řř();
}
