// E0515
pub static ON: Option<u8> = None; pub const XO: Option<u8> = None; pub const fn cf(x: i32) -> i32 { x }
fn a() -> std::slice::Iter<'static, i32> { [const { XO.is_some() as i32 }, cf(2)].iter() } //~ ERROR
fn main() {}
