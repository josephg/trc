struct P(*const u8); struct U; trait F { fn b(&self) -> impl Sized + Send; } impl F for U { fn b(&self) -> impl Sized { P(0 as *const u8) } } fn main() {}
