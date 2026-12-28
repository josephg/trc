use lab::*; fn sum<I>(i: I) -> u32 where I: IntoIterator, I::Item: Into<u32> { let mut n = 0; for x in i { n += x.into(); } n }
fn main() { let mut v = Vec::new(); v.push(1u8); v.push(2); show!(sum(v)); }
