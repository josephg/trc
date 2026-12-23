// E0133: the call is unsafe
extern "C" { fn printf(f: *const i8, ...) -> i32; }
fn main() { let p: unsafe extern "C" fn(*const i8, ...) -> i32 = printf; p(std::ptr::null(), 1); }
