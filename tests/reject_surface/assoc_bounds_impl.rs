struct S; impl Iterator<Item: Copy> for S { type Item = u8; fn next(&mut self) -> Option<u8> { None } } fn main() {}
