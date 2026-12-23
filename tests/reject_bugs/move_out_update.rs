struct N(u8); struct W { a: N, b: u8 } fn f(w: &W) -> W { W { b: 1, ..*w } } fn main() {}
