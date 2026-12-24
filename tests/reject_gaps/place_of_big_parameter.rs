#![crate_type = "lib"]
pub struct Big([u8; 1 << 62]);
fn unused(_x: Big) {}
pub fn foo(_x: Big) {} //~ ERROR
