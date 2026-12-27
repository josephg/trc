pub static ON: Option<u8> = None; pub const XO: Option<u8> = None; pub const fn cf(x: i32) -> i32 { x }
fn a() -> &'static i32 { const { cf(*&cf(1)); &(cf(3) + 1) } }
fn main() {}
