use lab::*; fn main() { fn a() -> u8 { 1 } let x = { fn a() -> u8 { 2 } let y = { fn b() -> u8 { a() } b() }; y * 10 + a() }; show!(x, a()); }
