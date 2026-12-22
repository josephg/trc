trait Int { type T; } trait N {} impl N for <u8 as Int>::T {} fn main() {}
