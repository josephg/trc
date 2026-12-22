// rustc: error[E0107]: constant takes 0 generic arguments but 1 generic argument was supplied
const C: u8 = 3; fn main() { C::<u8>; }
