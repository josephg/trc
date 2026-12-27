// What `-C target-cpu` makes other instructions of: counting bits, shifts, rotations, rounding, arithmetic of floats.
// The answers are the same for each processor; tests/cpus.py compiles this for all of them.
use std::hint::black_box as b;

macro_rules! bits {
    ($($t:ty)*) => { $( {
        let mut all: Vec<$t> = vec![0, 1, 2, <$t>::MAX, <$t>::MIN, <$t>::MAX / 3, <$t>::MAX / 5 * 2];
        for i in 0..<$t>::BITS { all.push((1 as $t) << i); }
        let mut sum = 0u64;
        for &x in &all {
            let x = b(x);
            for n in [x.count_ones(), x.count_zeros(), x.leading_zeros(), x.trailing_zeros(), x.leading_ones(), x.trailing_ones()] {
                sum = sum.wrapping_mul(31).wrapping_add(n as u64);
            }
            for n in 0..<$t>::BITS {
                let n = b(n);
                for y in [x << n, x >> n, x.rotate_left(n), x.rotate_right(n), x.rotate_left(3), x.wrapping_shl(n + 100)] {
                    sum = sum.wrapping_mul(31).wrapping_add(y as u64);
                }
            }
            sum += x.is_positive_power() as u64;
        }
        println!("{} {sum:x}", stringify!($t));
    } )* }
}
trait Power { fn is_positive_power(self) -> bool; }
macro_rules! power { ($($t:ty)*) => { $( impl Power for $t { fn is_positive_power(self) -> bool { self.count_ones() == 1 } } )* } }
power!(u8 u16 u32 u64 usize i8 i16 i32 i64 isize);

/// Many values at once, so that registers of all numbers take part.
#[inline(never)]
fn many(x: [u64; 8], n: u32) -> u64 {
    let [a, c, d, e, f, g, h, i] = x;
    let (a1, c1, d1, e1) = (a << (n & 63), c >> (n & 63), d.rotate_left(n), e.count_ones() as u64);
    let (f1, g1, h1, i1) = (f.leading_zeros() as u64, g.trailing_zeros() as u64, h << (a & 63), i.count_ones() as u64);
    (a1 ^ c1 ^ d1 ^ e1 ^ f1 ^ g1 ^ h1 ^ i1).wrapping_add(a ^ c ^ d ^ e ^ f ^ g ^ h ^ i)
}
#[inline(never)]
fn floats(v: [f64; 8]) -> f64 {
    let [a, c, d, e, f, g, h, i] = v;
    let (x, y, z) = (a - c, d * e, f / g);
    let w = (h - i).abs() - (-x) * y;
    (x - y) / (z + 1.0) + w * (c - a) - (e / d) + (g - f) * z.sqrt() - i
}
fn main() {
    bits!(u8 u16 u32 u64 usize i8 i16 i32 i64 isize);
    println!("{:x}", many(b([3, 1 << 63, 0xffff, 12345678901234567, 0, 1 << 40, 77, u64::MAX]), b(13)));
    println!("{:?} {:?}", (b(-5i64)) >> b(1), (b(-5i32)) >> b(1));
    let l = [0.0f64, -0.0, 0.5, -0.5, 1.5, 2.5, -2.5, 1e300, -7.999, 4503599627370497.5, f64::INFINITY, f64::NAN, 0.49999999999999994];
    for x in l {
        let x = b(x);
        println!("{:?} {:?} {:?} {:?} {:?}", x.floor(), x.ceil(), x.trunc(), x.round(), x.round_ties_even());
        let y = b(x as f32);
        println!("{:?} {:?} {:?} {:?} {:?} {:?} {:?}", y.floor(), y.ceil(), y.trunc(), y.round(), y.fract(), -y, y.abs());
    }
    println!("{:?}", floats(b([1.5, 2.25, 3.0, 4.0, 5.5, 6.5, 7.0, 8.125])));
    println!("{:?}", (b(1.5f32) - b(2.0)) / b(3.0) * b(7.0) + b(0.1));
}
