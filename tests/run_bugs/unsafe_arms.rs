unsafe fn u(x: i32) -> i32 { x } fn s(x: i32) -> i32 { x + 1 }
fn pick(n: i32) -> unsafe fn(i32) -> i32 { if n == 0 { s } else if n == 1 { u } else { |x| x + 5 } }
fn main() { for n in 0..3 { let f = match n { 0 => s, 1 => u, _ => |x| x + 2 }; let g = if n == 0 { |x| x * 10 } else if n == 1 { s } else { u }; let a = [|x| x + 7, u, s]; unsafe { assert!(f(1) == [2, 1, 3][n as usize]); assert!(g(3) == [30, 4, 3][n as usize]); assert!(a[n as usize](1) == [8, 1, 2][n as usize]); assert!(pick(n)(1) == [2, 1, 6][n as usize]); } } }
