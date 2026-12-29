#![feature(f16, f128)]
use std::hint::black_box as b;
fn main() {
    let x: f16 = b(1.5); let y: f16 = b(0.1);
    println!("{:x} {:x} {:x} {:x} {}", (x + y).to_bits(), (x * y).to_bits(), (x / y).to_bits(), (-x).to_bits(), x > y);
    println!("{} {} {:x} {:x}", x as i32, x as f64, (b(3u8) as f16).to_bits(), (b(1e6f64) as f16).to_bits());
    println!("{:x} {:x} {:x}", x.sqrt().to_bits(), x.floor().to_bits(), (-x).abs().to_bits());
    let q: f128 = b(1.1); let r: f128 = b(-7.25);
    println!("{:x} {:x} {:x} {:x} {:x}", (q + r).to_bits(), (q - r).to_bits(), (q * r).to_bits(), (q / r).to_bits(), (r % q).to_bits());
    println!("{} {} {:x} {:x} {}", r as i64, r as f32, (b(77u64) as f128).to_bits(), (b(-3i8) as f128).to_bits(), q < r);
    println!("{:x} {:x} {}", (-q).to_bits(), (x as f128).to_bits(), q as u128);
    const C: f16 = 2.0 * 3.5; const D: f128 = 1.0 / 3.0;
    println!("{:x} {:x}", C.to_bits(), D.to_bits());
    println!("{} {} {} {:?} {:?}", b(12u32).count_ones(), b(12i8).leading_zeros(), b(0x1234u16).swap_bytes(), b(i64::MAX).overflowing_mul(b(-3)), b(200u8).checked_add(100));
    println!("{} {} {} {}", b(-5i8).reverse_bits(), b(0x81u8).rotate_left(1), b(-2.5f32).round_ties_even(), b(2.5f64).round());
}
