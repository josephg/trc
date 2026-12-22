// E0308: a variadic fn is no pointer to one that is not
extern "C" { fn printf(f: *const i8, ...) -> i32; }
fn main() { let _p: unsafe extern "C" fn(*const i8) -> i32 = printf; }
