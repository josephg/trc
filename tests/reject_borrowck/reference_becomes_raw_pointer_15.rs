// lifetime
pub struct In<'a>(std::cell::Cell<&'a u8>); pub fn rd<T>(p: *const T) -> T { loop {} } pub fn wr<T>(p: *mut T, x: T) {} pub fn gi<T>(p: T) -> T { p } pub struct Hl<T> { p: *const T }
fn a29<'a, 'b>(v: &mut &'a [u8], w: &'b [u8]) { unsafe { std::ptr::swap(v, &mut &*w); } } //~ ERROR
fn main() {}
