struct R<'a>(&'a u8);
mod m { use super::*; pub struct S(R); } fn main() {}
