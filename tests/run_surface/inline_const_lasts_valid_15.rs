pub static ON: Option<u8> = None; pub const XO: Option<u8> = None; pub const fn cf(x: i32) -> i32 { x }
fn a() -> std::slice::Iter<'static, Option<String>> { [const { None::<String> }].iter() }
fn main() {}
