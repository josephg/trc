struct D; struct U; trait F { fn b(&self) -> impl Copy; } impl F for U { fn b(&self) -> D { D } } fn main() {}
