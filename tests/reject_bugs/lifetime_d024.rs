fn f<'a>() { let x: fn(&u8, &'a u8) -> &u8 = |x, y| y; } fn main() {}
