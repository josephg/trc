struct R<'a>(&'a u8);
mod m { pub fn g() -> crate::R { loop {} } } fn main() {}
