use std::mem::size_of_val as sz;
struct P { a: *mut (u64, u64), b: [u8; 100] }
fn main() { let mut t = (1u64, 2u64); let mut p = P { a: &mut t, b: [0; 100] };
  let c = || unsafe { (*p.a).1 = 5; }; c(); println!("{}", sz(&c)); fn is_fn(_: &impl Fn()) {} is_fn(&c);
  let c = move || unsafe { (*p.a).1 += 5; }; c(); println!("{}", sz(&c)); let mut d = || p.b[3] += 1; d(); println!("{}", sz(&d)); println!("{:?} {}", t, p.b[3]); }
