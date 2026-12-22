struct D; struct U; trait F { fn b(&self) -> impl Copy; } impl F for U { fn b(&self) -> impl Sized { D } } fn main() {}
