fn f<'a>(x: fn(u8) -> &'a u8) -> &u8 { loop {} } fn main() {}
