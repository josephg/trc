fn f(a: &i32) {
    unsafe { *(a as *const i32 as *mut i32) = 1; } //~ ERROR
}
fn main() { f(&2); }
