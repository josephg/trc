trait F { type O<const N: usize>; } struct A; impl F for A { type O<const N: u8> = u8; } fn main() {}
