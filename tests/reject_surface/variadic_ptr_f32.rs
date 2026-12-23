// E0617: f32 becomes c_double
extern "C" { fn printf(f: *const i8, ...) -> i32; }
fn main() { let p = printf as unsafe extern "C" fn(*const i8, ...) -> i32; unsafe { p(std::ptr::null(), 1f32); } }
