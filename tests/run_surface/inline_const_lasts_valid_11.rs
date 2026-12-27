pub static ON: Option<u8> = None; pub const XO: Option<u8> = None; pub const fn cf(x: i32) -> i32 { x }
fn a<T>() -> &'static usize { &const { std::mem::size_of::<T>() } }
fn main() {}
