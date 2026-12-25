// A literal that is cast has the type that it is cast to, also behind `-` and `!`, in parentheses and blocks, and as an argument of a macro.
#![deny(overflowing_literals)]
macro_rules! a { ($i:expr) => { ($i as i128) } }
macro_rules! b { ($i:expr) => { ($i as f32).to_bits() } }
macro_rules! h { ($i:expr) => { $i as u64 } }
fn main() {
  println!("{}", a!(18446744073709551616));
  println!("{}", a!(-18446744073709551616));
  println!("{}", (18446744073709551616) as i128);
  println!("{}", -18446744073709551616 as i128);
  println!("{}", (!18446744073709551616) as i128);
  println!("{}", !18446744073709551616 as i128);
  println!("{}", a!({18446744073709551616}));
  println!("{}", unsafe {18446744073709551616} as i128);
  println!("{}", a!(3000000000));
  println!("{}", a!(-3000000000));
  println!("{}", h!(3000000000));
  println!("{}", h!(!3000000000));
  println!("{}", h!(!0));
  println!("{}", (3000000000) as u64);
  println!("{}", (!0) as u64);
  println!("{}", (!1) as u32 as u64);
  println!("{}", b!(16777217.0000000001));
  println!("{}", b!(-16777217.0000000001));
  println!("{}", (16777217.0000000001 as f32).to_bits());
  println!("{}", (-16777217.0000000001 as f32).to_bits());
  println!("{}", ((-16777217.0000000001) as f32).to_bits());
  println!("{:?}", (0xdeadbeef00) as *const u8);
}
