struct S; impl Iterator<Item = u8> for S { type Item = u8; fn next(&mut self) -> Option<u8> { None } } fn main() {}
