// E0716
pub static ON: Option<u8> = None; pub const XO: Option<u8> = None; pub const fn cf(x: i32) -> i32 { x }
fn a() -> &'static i32 { const { let x = &(XO.is_some() as i32); x } } //~ ERROR
fn main() {}
