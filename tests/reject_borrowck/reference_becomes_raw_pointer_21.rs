// E0521
pub struct In<'a>(std::cell::Cell<&'a u8>); pub fn rd<T>(p: *const T) -> T { loop {} } pub fn wr<T>(p: *mut T, x: T) {} pub fn gi<T>(p: T) -> T { p } pub struct Hl<T> { p: *const T }
fn a37<'a>(o: &'a u8, m: &mut std::mem::MaybeUninit<&'static u8>) { unsafe { std::ptr::write(m.as_mut_ptr(), o) } } //~ ERROR
fn main() {}
