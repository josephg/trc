pub static ON: Option<u8> = None; pub const XO: Option<u8> = None; pub const fn cf(x: i32) -> i32 { x }
fn a() -> &'static (i32, i32) { &(const { let x = 1; x + cf(1) }, 2) }
fn main() {}
