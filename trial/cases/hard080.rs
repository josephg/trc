use lab::*; fn main() { let n = 3; let f = move |x: i32| x + n; let g = f; show!(f(1), g(2)); }
