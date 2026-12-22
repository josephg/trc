struct R<'a>(&'a u8);
mod m { use super::R as Q; pub struct S(Q); } fn main() {}
