use lab::*; fn main() { let a = 3; let r = &a; let v: Vec<i32> = (1..4).collect(); show!(r + 1, *r * r, v[0] + r); let mut s = 0; for x in &v { s += x; } show!(s); }
