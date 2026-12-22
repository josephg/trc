struct R<'a>(&'a u8);
mod m { pub struct R; pub fn f() -> R { R } pub fn g() -> super::R { loop {} } } fn main() {}
