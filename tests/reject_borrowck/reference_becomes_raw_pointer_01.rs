// lifetime
pub struct In<'a>(std::cell::Cell<&'a u8>); pub fn rd<T>(p: *const T) -> T { loop {} } pub fn wr<T>(p: *mut T, x: T) {} pub fn gi<T>(p: T) -> T { p } pub struct Hl<T> { p: *const T }
fn a1<'a>(o: &'a &'a u8) -> &'static u8 { unsafe { std::ptr::read(o) } } //~ ERROR
fn main() {}
