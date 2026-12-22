unsafe fn u(x: i32) -> i32 { x } fn s(x: i32) -> i32 { x + 1 } fn main() { let c = 1 == 1; let f = match 3 { 1 => |x: i32| x, 2 => |x: i32| x + 1, _ => u }; }
