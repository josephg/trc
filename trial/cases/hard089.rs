use lab::*; fn main() { let k = 3; let v: Vec<usize> = (0..10).filter(|x| x % k == 1).map(|x| x * x).collect(); show!(v); let s = v.iter().fold(0, |a, b| a + b); show!(s); }
