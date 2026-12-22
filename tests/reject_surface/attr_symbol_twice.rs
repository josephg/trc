#[no_mangle] pub extern "C" fn f() {} #[export_name = "f"] pub extern "C" fn g() {} fn main() { f(); g(); }
