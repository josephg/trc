use lab::*; fn main() { let f = |x: i32| { if x > 2 { return "big" } "small" }; show!(f(1), f(3)); }
