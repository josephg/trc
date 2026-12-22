trait Int { type T; } impl Int for u8 { type T = i32; } impl Clone for <u8 as Int>::T { fn clone(&self) -> Self { *self } } fn main() {}
