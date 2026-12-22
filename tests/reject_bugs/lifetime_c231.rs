fn f<F>(x: F) where F: Fn(&u8, &u8) -> &u8, F: Copy {} fn main() {}
