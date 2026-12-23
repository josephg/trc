// flags: -O
// Loops whose test moves to their end: `continue`, none and one round, a test that is known, checked arithmetic that is the same in each round and would overflow if a round were run.
#[inline(never)] fn id<T>(x: T) -> T { x }
#[inline(never)] fn none(n: usize, a: u32, b: u32, v: &[u32], i: usize) -> u32 { let (mut k, mut s) = (0, 1); while k < n { s += a * b - 7; s += v[i]; k += 1; } s }
#[inline(never)] fn skips(v: &[u32], m: u32) -> (u32, usize) { let (mut i, mut s) = (0, 0); while i < v.len() { let x = v[i]; i += 1; if x % 3 == 0 { continue; } if x % 7 == 0 { i += 1; continue; } if x > m { break; } s += x; } (s, i) }
#[inline(never)] fn nested(n: usize) -> usize { let (mut i, mut s) = (0, 0); 'a: while i != n { i += 1; let mut j = i; while j > 0 { j -= 1; if (i ^ j) % 5 == 4 { continue 'a; } if s > 500 { break 'a; } s += i * n + j; } s += 1; } s * 1000 + i }
#[inline(never)] fn known(b: bool) -> u32 { let (mut k, mut s) = (0, 0); while k < 3 { s += k * 2 + b as u32; k += 1; } while k < 3 { s += 100; } while 5 > k { k += 1; s ^= k; } s }
#[inline(never)] fn swap(mut a: u64, mut b: u64) -> u64 { while b != 0 { let t = a % b; a = b; b = t; } a }
#[inline(never)] fn grows(v: &mut [i32; 8]) -> i32 { let mut k = 0; while v[7] < 50 { v[7] += v[k]; v[k] = v[7] / 2; k = (k + 1) % 7; } v[7] * 10 + k as i32 }
#[inline(never)] fn it(v: &[u8]) -> (u32, usize) { let mut s = 0; let mut n = 0; for x in v { if *x == b' ' { continue; } s = s * 3 + *x as u32; n += 1; } (s, n) }
#[inline(never)] fn chars(v: &str) -> u32 { let mut s = 0u32; let mut c = v.bytes().peekable(); while let Some(b) = c.next() { while c.peek() == Some(&b) { c.next(); s += 1; } s += b as u32; } s }
fn main() {
    println!("{} {}", none(id(0), 1 << 20, 1 << 20, &[], 9), none(id(3), 4, 5, &[1, 2], 1));
    println!("{:?} {:?} {:?}", skips(&[1, 3, 14, 100, 5, 60, 4], 50), skips(&[], 1), skips(&[2, 70, 8, 8], 9));
    println!("{} {} {} {}", nested(id(9)), nested(id(0)), known(id(true)), swap(id(48), 36));
    println!("{} {:?} {:?} {}", grows(&mut [1, 2, 3, 4, 5, 6, 7, 8]), it(b"ab c d"), it(b""), chars("aabcccd"));
}
