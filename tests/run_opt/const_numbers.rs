// Numbers that a const holds are known where it is read: a wide base to divide by, the length of a slice, fields.
use std::hint::black_box as b;
const DIGITS: &[u8] = b"0123456789abcdef";
const WIDE: u128 = DIGITS.len() as u128; const BIG: u128 = 1 << 100; const NEG: i128 = -(1 << 70); const TEN: u128 = 10; const LAST: i128 = i128::MIN;
#[derive(Clone, Copy)] struct S { a: u8, b: i16, c: u64, d: i128, e: &'static str, f: Option<u32>, g: f64 }
const S1: S = S { a: 200, b: -3, c: u64::MAX, d: -1, e: "four", f: Some(9), g: 1.5 };
static LATE: [u128; 2] = [8, 3]; static mut CHANGES: u128 = 4;
struct T<const N: u32>; impl<const N: u32> T<N> { const P: u128 = 1 << N; const Q: i128 = -(1 << N); }
#[inline(never)] fn base<const N: u32>(x: u128) -> (u128, u128, i128, i128) { (x / T::<N>::P, x % T::<N>::P, x as i128 / T::<N>::Q, x as i128 % T::<N>::Q) }
#[inline(never)] fn all(x: u128) -> [u128; 8] { [x / WIDE, x % WIDE, x / BIG, x % BIG, x / TEN, x % TEN, x.wrapping_mul(WIDE), x ^ BIG] }
#[inline(never)] fn signed(x: i128) -> [i128; 6] { [x / NEG, x % NEG, x.wrapping_sub(NEG), x & NEG, x / LAST, x.wrapping_add(LAST)] }
#[inline(never)] fn compared(x: i128, y: u128) -> [bool; 6] { [x < NEG, x == LAST, x > S1.d, y >= BIG, y == WIDE, y < TEN] }
#[inline(never)] fn at(i: usize) -> Option<u8> { if i < DIGITS.len() { Some(DIGITS[i]) } else { None } }
#[inline(never)] fn fields(x: i128) -> (u8, i16, u64, i128, usize, Option<u32>, f64) { (S1.a.wrapping_add(x as u8), S1.b - x as i16, S1.c ^ x as u64, S1.d * x, S1.e.len(), S1.f, S1.g) }
#[inline(never)] fn statics(x: u128) -> u128 { unsafe { CHANGES += 1; x / LATE[0] + x / LATE[1] + x / CHANGES } }
fn main() {
    for x in [0, 1, 15, 16, 12345678901234567890123456789, u128::MAX / 3, u128::MAX, 1 << 100, 1 << 127] {
        println!("{:?} {:?} {:?}", all(b(x)), signed(b(x as i128)), compared(b(x as i128), b(x)));
        println!("{:?} {:?} {:?} {}", base::<3>(b(x)), base::<64>(b(x)), base::<90>(b(x)), statics(b(x)));
        println!("{x} {x:b} {x:o} {x:x} {x:#X} {:?} {:e}", x as i128, x);
    }
    println!("{:?} {:?} {:?}", at(b(15)), at(b(16)), fields(b(2)));
}
