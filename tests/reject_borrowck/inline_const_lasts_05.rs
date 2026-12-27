// E0515
pub static ON: Option<u8> = None; pub const XO: Option<u8> = None; pub const fn cf(x: i32) -> i32 { x }
fn a(b: bool) -> &'static i32 { if b { const { &cf(1) } } else { &(cf(1)) } } //~ ERROR
fn main() {}
