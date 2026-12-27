// E0515
pub static ON: Option<u8> = None; pub const XO: Option<u8> = None; pub const fn cf(x: i32) -> i32 { x }
fn a() -> &'static i32 { &(XO.is_some() as i32) } //~ ERROR
fn main() {}
