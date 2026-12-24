fn f<T>(a: &T) -> &mut T {
    unsafe { &mut *((a as *const T) as *mut T) } //~ ERROR
}
fn main() { f(&2); }
