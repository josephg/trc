trait S { type I; } impl S for i32 { type I = u8; } struct U; trait F { fn b(&self) -> impl S<I = i32>; } impl F for U { fn b(&self) -> impl S { 1 } } fn main() {}
