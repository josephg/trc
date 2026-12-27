// E0515
pub static ON: Option<u8> = None; pub const XO: Option<u8> = None; pub const fn cf(x: i32) -> i32 { x }
fn a(n: i32) -> std::slice::Iter<'static, i32> { [const { 1 + cf(1) }, n].iter() } //~ ERROR
fn main() {}
