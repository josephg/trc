struct U; trait F { fn b(&self) -> Option<impl Copy>; } impl F for U { fn b(&self) -> i32 { 1 } } fn main() {}
