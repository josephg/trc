// E0716
pub static ON: Option<u8> = None; pub const XO: Option<u8> = None; pub const fn cf(x: i32) -> i32 { x }
pub const fn id(x: &i32) -> &i32 { x } fn a() -> &'static i32 { const { id(&cf(1)) } } //~ ERROR
fn main() {}
