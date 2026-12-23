const F: [u8; 3] = [1; 3]; fn main() { let f = |x: u8| x; let b: [u8; 4] = unsafe { std::mem::transmute(F) }; }
