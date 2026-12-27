// E0515
pub static ON: Option<u8> = None; pub const XO: Option<u8> = None; pub const fn cf(x: i32) -> i32 { x }
fn a() -> std::slice::Iter<'static, std::cell::Cell<i32>> { [const { std::cell::Cell::new(1) }].iter() } //~ ERROR
fn main() {}
