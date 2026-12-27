#[no_mangle] pub extern "C" fn café() {} //~ ERROR
#[export_name = "ü"] pub fn u() {}
#[no_mangle] pub fn plain() {}
fn main() {}
