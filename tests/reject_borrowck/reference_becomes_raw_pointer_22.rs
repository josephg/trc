// lifetime
pub struct In<'a>(std::cell::Cell<&'a u8>); pub fn rd<T>(p: *const T) -> T { loop {} } pub fn wr<T>(p: *mut T, x: T) {} pub fn gi<T>(p: T) -> T { p } pub struct Hl<T> { p: *const T }
fn a48<'a>(mut v: &'a [u8]) -> *mut &'static [u8] { let p = &raw mut v; v = &[]; p } //~ ERROR
fn main() {}
