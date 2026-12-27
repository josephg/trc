// lifetime
pub struct In<'a>(std::cell::Cell<&'a u8>); pub fn rd<T>(p: *const T) -> T { loop {} } pub fn wr<T>(p: *mut T, x: T) {} pub fn gi<T>(p: T) -> T { p } pub struct Hl<T> { p: *const T }
fn a20<'a>(o: &'a [&'a u8; 3]) -> *const &'static u8 { o as *const &'static u8 } //~ ERROR
fn main() {}
