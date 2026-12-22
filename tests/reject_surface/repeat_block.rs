struct D(u8); fn f(x: D) { let _a = [{ const C: u8 = 1; D(C) }; 2]; let _b = [x; 1 + 1]; } fn main() {}
