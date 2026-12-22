fn f(_x: u8, _y: u8) {} fn main() { f(1, #[cfg(any())] 2); }
