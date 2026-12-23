// Division by constants, which needs no division: each type by many divisors, at the ends of the type, at multiples and at random numbers.
extern "C" { fn putchar(c: i32) -> i32; }
struct R(u64);
impl R { fn n(&mut self) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; self.0 } }
fn mix(h: u64, x: u64) -> u64 { (h ^ x).wrapping_mul(0x9E3779B97F4A7C15).rotate_left(23) }
fn show(h: u64) { let mut i = 60; loop { let d = (h >> i & 15) as i32; unsafe { putchar(if d > 9 { 87 + d } else { 48 + d }); } if i == 0 { break; } i -= 4; } unsafe { putchar(10); } }
macro_rules! by {
    ($t:ident: $($d:literal)*) => { $( {
        const D: $t = $d;
        #[inline(never)] fn q(x: $t) -> $t { x / D }
        #[inline(never)] fn r(x: $t) -> $t { x % D }
        // Both, with other values alive, and the operand used again.
        #[inline(never)] fn all(a: $t, b: u64, c: u64, d: u64, e: u64, f: u64, y: &mut u64) -> u64 { let z = *y; let n = a / D; let h = (n ^ a % D ^ a) as u64; *y = z ^ h; mix(mix(mix(b, c), mix(d, e)), mix(f, z)) ^ (n as u64).wrapping_add(b ^ (a % D) as u64) }
        let (mut s, mut h, mut y, mut i) = (R(88172645463325252), 0u64, 1u64, 0u64);
        while i < 600 {
            let x = s.n();
            let x = if i < 40 { (i as $t).wrapping_sub(20 as $t) } else if i < 80 { <$t>::MAX.wrapping_add(i as $t).wrapping_sub(60 as $t) } else if i < 120 { (D as u64).wrapping_mul(x >> (x & 63)).wrapping_add(i % 3).wrapping_sub(1) as $t } else { (x >> (i & 63)) as $t };
            h = mix(mix(h, q(x) as u64), r(x) as u64); h = mix(h, all(x, h, i, 3, 4, 5, &mut y)); i += 1;
        }
        show(h ^ y);
    } )* };
}
fn main() {
    by!(u8: 2 3 5 6 7 10 11 13 25 60 64 85 100 127 128 129 254 255);
    by!(u16: 2 3 5 7 10 11 100 125 641 1000 1024 10000 32767 32768 32769 65534 65535);
    by!(u32: 2 3 5 6 7 9 10 11 12 13 25 28 60 100 125 625 641 1000 1024 3600 10000 86400 1000000 1000000007 2147483647 2147483648 2147483649 3000000019 4294967294 4294967295);
    by!(u64: 2 3 5 6 7 9 10 11 12 13 14 25 28 60 100 125 625 641 1000 1024 3600 10000 86400 1000000 1000000007 2147483647 2147483648 4294967297 1000000000000 6700417 4611686018427387905 9223372036854775807 9223372036854775808 9223372036854775809 18446744073709551614 18446744073709551615);
    by!(i8: 2 3 5 7 10 64 100 126 127 -2 -3 -5 -7 -10 -64 -100 -127 -128);
    by!(i16: 2 3 5 7 10 100 641 1000 1024 10000 16384 32767 -2 -3 -7 -10 -100 -1024 -32767 -32768);
    by!(i32: 2 3 5 6 7 9 10 11 12 13 25 60 100 125 625 641 1000 1024 86400 1000000007 1073741824 1073741825 2147483646 2147483647 -2 -3 -5 -7 -10 -13 -1024 -1000000007 -2147483647 -2147483648);
    by!(i64: 2 3 5 6 7 9 10 11 12 13 25 60 100 125 625 641 1000 1024 86400 1000000007 2147483648 4294967296 6700417 4611686018427387904 4611686018427387905 9223372036854775807 -2 -3 -5 -7 -10 -13 -1024 -1000000007 -2147483648 -4294967296 -9223372036854775807 -9223372036854775808);
}
