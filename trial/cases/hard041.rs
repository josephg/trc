use lab::*; fn main() { let mut q = 1; let r = [10, 20, 30][q] + { q = 2; q as i32 }; show!(r); }
