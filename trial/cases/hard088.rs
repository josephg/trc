use lab::*; fn main() { let f = |(a, b): (u8, u8), [c, _]: [u8; 2]| a + b * c; show!(f((1, 2), [3, 4])); }
