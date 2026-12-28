use lab::*; fn main() { let mut x = 1; let f = || x + 1; show!(f()); x = 5; show!(x); let g = move || x + 1; x = 7; show!(g(), x); }
