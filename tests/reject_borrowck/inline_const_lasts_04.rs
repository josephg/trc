// E0515
pub static ON: Option<u8> = None; pub const XO: Option<u8> = None; pub const fn cf(x: i32) -> i32 { x }
fn a() -> &'static i32 { let x = const { &cf(1) }; let y = &cf(2); y } //~ ERROR
fn main() {}
