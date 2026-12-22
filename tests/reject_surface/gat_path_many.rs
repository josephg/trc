trait H { fn h() {} } impl H for u8 {} trait F { type O<T>: H; type P: H; } fn g<G: F>() { <G as F>::O::<u8, u8>::h(); } fn main() {}
