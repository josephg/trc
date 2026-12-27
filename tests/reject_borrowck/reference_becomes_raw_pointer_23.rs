// E0308
pub struct In<'a>(std::cell::Cell<&'a u8>); pub fn rd<T>(p: *const T) -> T { loop {} } pub fn wr<T>(p: *mut T, x: T) {} pub fn gi<T>(p: T) -> T { p } pub struct Hl<T> { p: *const T }
fn a50<'a>(v: &'a u8) -> &'static u8 { unsafe { *&raw const *v } } //~ ERROR
fn main() {}
