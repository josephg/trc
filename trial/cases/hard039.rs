use lab::*; fn main() { let mut a = [1, 2]; let mut i = 0; a[i] = { i = 1; 7 }; show!(a[0], a[1], i); }
