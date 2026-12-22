struct U; trait F { fn b(&self) -> impl Copy { 1 } } impl F for U {} fn main() { let _x: i32 = U.b(); }
