fn f(_: &[u8]) {} fn main() { f(&&[1u8, 2]); }
