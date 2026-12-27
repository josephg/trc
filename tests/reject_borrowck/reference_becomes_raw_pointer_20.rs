// lifetime
pub struct In<'a>(std::cell::Cell<&'a u8>); pub fn rd<T>(p: *const T) -> T { loop {} } pub fn wr<T>(p: *mut T, x: T) {} pub fn gi<T>(p: T) -> T { p } pub struct Hl<T> { p: *const T }
fn a36<'a>(o: Box<&'a u8>) -> *mut &'static u8 { Box::into_raw(o) } //~ ERROR
fn main() {}
