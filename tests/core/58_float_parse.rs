// `f64::from_str` and `f32::from_str`: the shortest text gives the same number again, hard cases of rounding, and what is no number.
use std::str::FromStr;
use std::fmt::{self, Write};
struct Buf([u8; 400], usize);
impl Write for Buf { fn write_str(&mut self, s: &str) -> fmt::Result { for b in s.bytes() { if self.1 == 400 { return Err(fmt::Error); } self.0[self.1] = b; self.1 += 1; } Ok(()) } }
fn main() {
    for s in ["3.14", "-3.14", "2.5E10", "2.5e-10", "5.", ".5", "0.5", "7", "007", "inf", "-inf", "+infinity", "NaN", "-nan", "1e400", "-1e400", "1e-400", "-0", "0e999", "4.9406564584124654e-324", "2.4703282292062327e-324", "2.4703282292062328e-324",
        "2.2250738585072011e-308", "2.2250738585072014e-308", "1.7976931348623157e308", "1.7976931348623159e308", "9007199254740993", "9007199254740992.99999999999999999999", "9007199254740993.00000000000000000001", "8.5e22", "1e23", "123456789012345678901234567890",
        "0.1000000000000000055511151231257827021181583404541015625", "0.10000000000000000555111512312578270211815834045410156250000000000000000001", "16777217", "16777216.99999999", "1.1754943508222875e-38", "3.4028235677973366e38", "6.631236846766476e-316", "1e-5000000000000000000000", "1e99999999999999999999",
        "", " 1", "1 ", "+", "-", ".", "e5", "1e", "1e+", "1.2.3", "0x10", "1_000", "infin", "nano", "--1", "1f32", "٣"] {
        match f64::from_str(s) { Ok(x) => println!("{s} {x:?} {:016x}", x.to_bits()), Err(e) => println!("{s} {e} {e:?}") }
        match s.parse::<f32>() { Ok(x) => println!("  {x:?} {:08x}", x.to_bits()), Err(e) => println!("  {e}") }
    }
    let mut r = 0x9e3779b97f4a7c15u64; let (mut n, mut h) = (0, 0u64);
    for i in 0..30000 {
        r ^= r << 13; r ^= r >> 7; r ^= r << 17;
        let x = f64::from_bits(if i % 3 == 0 { r } else if i % 3 == 1 { (r >> 12 | 0x3ff << 52) + ((r & 63) << 52) } else { (r % 100_000_000).wrapping_mul(1) }); let x = if i % 3 == 2 { (r % 100_000_000) as f64 / 1000.0 } else { x };
        let mut b = Buf([0; 400], 0); write!(b, "{x:?}").unwrap(); let t = std::str::from_utf8(&b.0[..b.1]).unwrap();
        let y: f64 = t.parse().unwrap(); if y.to_bits() != x.to_bits() && !(x != x && y != y) { println!("{t} {:x} {:x}", x.to_bits(), y.to_bits()); n += 1; }
        let z: f32 = t.parse().unwrap(); if z == z { h = h.wrapping_mul(31).wrapping_add(z.to_bits() as u64); }
        let mut b = Buf([0; 400], 0); write!(b, "{:.25e}", x).unwrap(); let t = std::str::from_utf8(&b.0[..b.1]).unwrap(); let y: f64 = t.parse().unwrap(); if y.to_bits() != x.to_bits() && x == x { println!("long {t}"); n += 1; }
    }
    println!("{n} {h:x}");
}
