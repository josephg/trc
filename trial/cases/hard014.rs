use lab::*; fn main() { let v: Vec<u8> = (0..4).map(|x| x * 2).collect(); show!(v); let w = (0..3).collect::<Vec<i64>>(); show!(w); }
