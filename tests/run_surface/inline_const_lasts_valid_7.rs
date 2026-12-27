pub static ON: Option<u8> = None; pub const XO: Option<u8> = None; pub const fn cf(x: i32) -> i32 { x }
fn a() -> &'static [bool; 2] { &[const { XO.is_some() }, true] }
fn main() {}
