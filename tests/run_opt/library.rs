//! Bodies of the library have no checks for overflow, those of the program do, and each keeps that where it is taken in.
use std::hint::black_box as b;
fn apply<T, R>(x: T, f: impl Fn(T) -> R) -> R { f(x) }
fn caught<T: std::fmt::Debug>(n: usize, l: &[T]) -> String { format!("{:?}", l.get(n)) }
fn shifts(n: u32) {
    println!("{} {} {} {}", 1u32.wrapping_shl(n), (-9i32).wrapping_shr(n), 0x81u8.wrapping_shl(n), (-7i16).wrapping_shr(n));
    println!("{:?} {:?} {:?} {:?}", 1u32.checked_shl(n), (-9i64).checked_shr(n), 1u8.checked_shl(n), 3u16.overflowing_shl(n));
    println!("{} {} {}", 0x81u8.rotate_left(n % 8), 0x8001u16.rotate_right(n % 16), 0x8000_0001u64.rotate_left(n % 64));
    println!("{} {} {}", 1u64 << (n & 63), 0x90u8 >> (n & 7), -1i16 << (n & 15));
}
fn sums(x: u8, y: i32) {
    println!("{} {} {} {}", x.wrapping_add(250), x.wrapping_mul(77), y.wrapping_neg(), y.wrapping_abs());
    println!("{:?} {:?} {:?} {:?}", x.checked_add(250), x.checked_mul(77), y.checked_neg(), y.checked_abs());
    println!("{:?} {:?} {} {}", x.overflowing_sub(200), y.overflowing_add(-1), x.saturating_add(250), y.saturating_sub(1));
    println!("{} {}", apply(x, |x| x / 2 + 1), [x, 1, 2].iter().map(|x| *x as u32).sum::<u32>());
}
fn hashes(l: &[u8]) -> u64 { let mut h = 0xcbf2_9ce4_8422_2325u64; for x in l { h = (h ^ *x as u64).wrapping_mul(0x100_0000_01b3); } h }
fn main() {
    for n in [0, 1, 7, 8, 15, 16, 31, 32, 33, 63, 64, 65, 200, u32::MAX] { shifts(b(n)); }
    for (x, y) in [(0, 0), (5, -1), (6, i32::MIN), (255, i32::MAX), (200, 1)] { sums(b(x), b(y)); }
    println!("{:x} {}", hashes(b(b"with and without")), caught(b(2), &[1, 2, 3]));
    println!("{} {}", b(-7i32).rem_euclid(3), b(-7i32).div_euclid(3));
    println!("{:?}", std::panic::Location::caller().line());
}
