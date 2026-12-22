struct U; trait F { fn b(&self) -> impl Sized; } impl F for U { fn b<T>(&self) {} } fn main() {}
