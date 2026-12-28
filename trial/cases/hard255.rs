use lab::*; fn fill(v: &mut Vec<u8>, f: &mut impl FnMut(u8) -> bool) { for i in 0..5 { if f(i) { v.push(i) } } }
fn main() { let mut v = Vec::new(); let mut seen = 0; fill(&mut v, &mut |i| { seen += 1; i % 2 == 0 }); show!(v, seen); }
