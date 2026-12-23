// flags: -C overflow-checks=off
// Sums, products, negations and shifts wrap in every type.
extern "C" { fn putchar(c: i32) -> i32; }
fn mix(h: u64, x: u64) -> u64 { (h ^ x).wrapping_mul(0x9E3779B97F4A7C15).rotate_left(23) }
fn show(h: u64) { let mut i = 60; loop { let d = (h >> i & 15) as i32; unsafe { putchar(if d > 9 { 87 + d } else { 48 + d }); } if i == 0 { break; } i -= 4; } unsafe { putchar(10); } }
static mut H: u64 = 0;
fn p(x: i128) { unsafe { H = mix(mix(H, x as u64), (x >> 64) as u64); } }
fn end() { unsafe { show(H); H = 0; } }
#[inline(never)] fn b<T>(x: T) -> T { x }
macro_rules! all { ($($t:ident)*) => { $( { let (lo, hi, one) = (<$t>::MIN, <$t>::MAX, 1 as $t);
    p((b(hi) + b(one)) as i128); p((b(lo) - b(one)) as i128); p((b(hi) + 1) as i128); p((b(lo) - 1) as i128); p((3 - b(hi)) as i128); end();
    p((b(hi) * b(hi)) as i128); p((b(hi) * 3) as i128); p((b(hi) * b(lo + 77)) as i128); end();
    let mut k = -3i32; while k < 140 { p((b(hi) << b(k)) as i128); p((b(lo + 5) >> b(k)) as i128); p((b(hi - 9) >> b(k as i64)) as i128); p((b(77 as $t) << b(k as u8)) as i128); p((b(77 as $t) << b(k as i128)) as i128); k += 1; } end();
    let mut x = b(hi); x += 5; x *= 3; x <<= b(200); x -= b(hi); p(x as i128); end(); } )* } }
macro_rules! neg { ($($t:ident)*) => { $( { p((-b(<$t>::MIN)) as i128); p((-b(<$t>::MIN + 1)) as i128); p(b(<$t>::MIN).abs() as i128); end(); } )* } }
fn main() {
    all!(u8 u16 u32 u64 i8 i16 i32 i64 u128 i128); neg!(i8 i16 i32 i64 i128);
    p(b(3u32).pow(b(40)) as i128); p([b(200u8), 100].iter().sum::<u8>() as i128); p([b(i128::MAX), 100].iter().sum::<i128>() as i128); end();
}
