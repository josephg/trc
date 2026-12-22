unsafe fn u(x: i32) -> i32 { x } fn s(x: i32) -> i32 { x + 1 } fn main() { let c = 1 == 1; let f = if c { s as fn(i32) -> i32 } else { u }; }
