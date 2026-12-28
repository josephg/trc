use lab::*; fn main() { let mut best = None; for i in 0..4 { if i % 3 == 1 { best = Some(i) } } show!(best); let _: Option<i64> = best; }
