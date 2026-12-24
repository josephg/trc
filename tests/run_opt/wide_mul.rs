// Products of 256 bits: core writes a `u128` in base 10 by one. Checked against long multiplication and by reading the numbers back.
use std::hint::black_box as b;
#[inline(never)] fn show(x: u128) -> String { format!("{x} {:e} {:?}", x, x as i128) }
/// Base 10 by hand.
fn digits(mut x: u128) -> String { let mut s = vec![]; loop { s.push(b'0' + (x % 10) as u8); x /= 10; if x == 0 { break; } } s.reverse(); String::from_utf8(s).unwrap() }
fn main() {
    let mut x = 0x0123_4567_89ab_cdef_0f1e_2d3c_4b5a_6978u128; let mut sum = 0u64;
    let edges = (0..128).flat_map(|i| [1u128 << i, (1u128 << i) - 1, u128::MAX << i, u128::MAX >> i]).chain((0..39).flat_map(|i| [10u128.pow(i) - 1, 10u128.pow(i), 10u128.pow(i) + 1]));
    for (i, e) in edges.enumerate() {
        let s = show(b(e));
        let (d, _) = s.split_once(' ').unwrap();
        assert_eq!((d, d.parse()), (&digits(e)[..], Ok(e)));
        for c in s.bytes() { sum = sum.wrapping_mul(31).wrapping_add(c as u64); }
        if i % 97 == 0 { println!("{s}"); }
    }
    for _ in 0..3000 {
        x = (x ^ x << 23 ^ x >> 41).wrapping_mul(0xda94_2042_e4dd_58b5);
        for y in [x, x >> 50, x >> 100] { let s = b(y).to_string(); assert_eq!(s, digits(y)); assert_eq!(s.parse(), Ok(y)); for c in s.bytes() { sum = sum.wrapping_mul(31).wrapping_add(c as u64); } }
    }
    println!("{sum:x}");
}
