trait Int { type T; } impl Int for u8 { type T = i32; } trait N {} impl N for i32 {} impl N for <u8 as Int>::T {} fn main() {}
