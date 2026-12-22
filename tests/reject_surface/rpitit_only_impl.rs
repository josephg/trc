struct U; trait F { fn b(&self) -> i32; } impl F for U { fn b(&self) -> impl Copy { 1 } } fn main() {}
