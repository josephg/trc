trait T { fn a<const N: usize>() -> usize; } impl T for u8 { fn a<const N: u8>() -> usize { 3 } } fn main() { }
