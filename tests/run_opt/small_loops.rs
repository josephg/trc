// Small loops of one fn that cannot all lie well by moving the fn: there are `nop`s in front of some.
use std::hint::black_box;

#[inline(never)]
fn many(a: &[u32], b: &[u8], n: u32) -> (u32, u32, usize, u32, u64) {
    let mut sum = 0u32;
    for x in a { sum = sum.wrapping_add(*x); }
    let mut xor = 0u32;
    for x in a { xor ^= x.rotate_left(3); }
    let zeros = b.iter().take_while(|x| **x == 0).count();
    let mut steps = 0;
    let mut k = n;
    while k != 1 { k = if k % 2 == 0 { k / 2 } else { 3 * k + 1 }; steps += 1; }
    let mut all = 0u64;
    for i in 0..n as u64 {
        for j in i..n as u64 { all += i ^ j; if all & 0xffff == 0x1234 { continue; } all ^= j; }
        for x in b { all = all.wrapping_mul(31) ^ *x as u64; }
    }
    (sum, xor, zeros, steps, all)
}

const WORTH: [u8; 6] = [9, 1, 2, 3, 5, 8];
/// The check in the loop knows its place, also behind `nop`s.
#[inline(never)]
fn stops(a: &[u8]) -> (u8, u8) {
    let mut most = 0;
    for x in a { if *x > most { most = *x; } }
    let mut sum = 0u8;
    for x in a { sum += WORTH[*x as usize]; }
    (most, sum)
}

struct Noisy(u32);
impl Drop for Noisy { fn drop(&mut self) { println!("drop {}", self.0); } }

fn main() {
    let a: Vec<u32> = (0..100).map(|x| x * x + 7).collect();
    println!("{:?}", many(black_box(&a), black_box(&[0, 0, 0, 5, 0, 9]), black_box(27)));
    println!("{:?}", stops(black_box(&[1, 2, 4])));
    let r = std::panic::catch_unwind(|| {
        let _n = Noisy(1);
        let mut few = 0;
        for x in black_box(&[3u32, 4]) { few += x; }
        println!("{few} {:?}", stops(black_box(&[0, 5, 6, 1])));
    });
    println!("{:?}", r.unwrap_err().downcast_ref::<String>());
}
