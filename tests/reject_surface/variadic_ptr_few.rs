// E0060: too few
extern "C" { fn printf(f: *const i8, ...) -> i32; }
fn main() { let p = printf as unsafe extern "C" fn(*const i8, ...) -> i32; unsafe { p(); } }
