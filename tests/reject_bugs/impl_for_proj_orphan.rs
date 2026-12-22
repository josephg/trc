trait Int { type T; } impl Int for u8 { type T = i32; } impl std::ops::Neg for <u8 as Int>::T { type Output = u8; fn neg(self) -> u8 { 1 } } fn main() {}
