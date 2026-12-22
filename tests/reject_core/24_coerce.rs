fn f(_: Option<&u8>) {} fn main() { let a = Some(&&1u8); f(a); }
