// lifetime
pub struct In<'a>(std::cell::Cell<&'a u8>); pub fn rd<T>(p: *const T) -> T { loop {} } pub fn wr<T>(p: *mut T, x: T) {} pub fn gi<T>(p: T) -> T { p } pub struct Hl<T> { p: *const T }
fn a51<'a>(v: &mut Vec<&'a u8>) -> *const Vec<&'static u8> { &raw const *v } //~ ERROR
fn main() {}
