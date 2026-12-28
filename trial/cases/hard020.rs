use lab::*; fn main() { let x = 3u8; show!(x.pow(3), x.wrapping_sub(5), 7i32.pow(2)); let c = x.checked_sub(4); show!(c); }
