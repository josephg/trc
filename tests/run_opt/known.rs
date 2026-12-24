// What the library asks about its arguments: `fill` with a number, `pow` with a known exponent or base, texts without arguments.
use std::hint::black_box as b;

#[inline(never)] fn zero(v: &mut [u64]) { v.fill(0); }
#[inline(never)] fn ones(v: &mut [i32]) { v.fill(-1); }
#[inline(never)] fn seven(v: &mut [u16]) { v.fill(7); }
#[inline(never)] fn wide(v: &mut [u128]) { v.fill(u128::MAX); }
#[inline(never)] fn given(v: &mut [u32], x: u32) { v.fill(x); }
#[inline(never)] fn chosen(v: &mut [u32], c: bool) { let x = if c { 0 } else { 3 }; v.fill(x); }
#[inline(never)] fn part(v: &mut [usize], i: usize, j: usize) { v[i..j].fill(0); }
#[inline(never)] fn powers(x: i32, e: u32) -> (i32, u64, i64, u32) { (x.pow(3), 2u64.pow(e), (-4i64).pow(e), 1u32.pow(e)) }
#[inline(never)] fn checked(x: i32, e: u32) -> (Option<i32>, Option<u8>, Option<i8>, Option<i64>) { (x.checked_pow(5), 2u8.checked_pow(e), (-2i8).checked_pow(e), 10i64.checked_pow(e)) }
#[inline(never)] fn wrapping(x: u32, e: u32) -> (u32, u32, u8, i8) { (x.wrapping_pow(7), 4u32.wrapping_pow(e), 2u8.wrapping_pow(e), (-2i8).wrapping_pow(e)) }
#[inline(never)] fn texts(x: u32) -> [String; 4] { [format!("only text"), format!("{x}"), format!(""), format!("{}", "text")] }

fn main() {
    let mut a = [5u64; 9]; zero(b(&mut a[1..8])); println!("{a:?}"); zero(b(&mut a[..0]));
    let mut c = [5i32; 5]; ones(b(&mut c[1..])); println!("{c:?}");
    let mut d = [5u16; 5]; seven(b(&mut d[..4])); println!("{d:?}");
    let mut e = [5u128; 3]; wide(b(&mut e[1..])); println!("{e:?}");
    let mut f = [5u32; 7]; given(b(&mut f[2..5]), b(0x0101_0102)); println!("{f:?}"); chosen(b(&mut f[..3]), b(true)); chosen(b(&mut f[4..]), b(false)); println!("{f:?}");
    let mut h = [5usize; 7]; part(b(&mut h), b(2), b(6)); println!("{h:?}");
    println!("{:?} {:?} {:?}", powers(b(-7), b(5)), powers(b(9), b(0)), powers(b(0), b(31)));
    for e in [0, 1, 6, 7, 8, 18, 19, 64, u32::MAX] { println!("{e}: {:?} {:?}", checked(b(73), b(e)), wrapping(b(12345), b(e))); }
    println!("{:?} {:?}", checked(b(74), b(2)), texts(b(12)));
    print!("text "); eprint!(""); println!();
}
