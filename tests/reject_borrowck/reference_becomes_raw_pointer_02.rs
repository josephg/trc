// lifetime
pub struct In<'a>(std::cell::Cell<&'a u8>); pub fn rd<T>(p: *const T) -> T { loop {} } pub fn wr<T>(p: *mut T, x: T) {} pub fn gi<T>(p: T) -> T { p } pub struct Hl<T> { p: *const T }
fn a4<'a, 'b>(o: &'a mut &'a u8, x: &'b u8) { unsafe { std::ptr::write(o, x) } } //~ ERROR
fn main() {}
