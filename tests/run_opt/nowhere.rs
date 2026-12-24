// What cannot happen by a promise of the program goes, with the branch to it, and what is known behind it is not mixed up.
use std::hint::{black_box, unreachable_unchecked};
#[inline(never)] fn next(x: i64) -> i64 { unsafe { x.checked_add_unsigned(1).unwrap_unchecked() } }
#[inline(never)] fn sum(a: i32, b: i32) -> i64 { let mut s = 0; for i in a..b { s += i as i64; } s }
#[inline(never)] fn back(a: i8, b: i8) -> i64 { let mut s = 0; for i in (a..=b).rev().step_by(3) { s = s ^ s << 2 ^ i as i64; } s }
#[inline(never)] fn ptr<'a>(x: Option<&'a u32>, y: &mut u32) -> &'a u32 { *y += 1; match x { Some(x) => x, None => unsafe { unreachable_unchecked() } } }
#[inline(never)] fn kinds(k: u8, x: u32) -> u32 { match k { 0 => x + 1, 1 => x * 2, 2 => x ^ 7, _ => unsafe { unreachable_unchecked() } } }
#[inline(never)] fn arms(k: u8, x: u32) -> (u32, u32) {
    let (mut a, mut b) = (1, 2);
    let r = if k > 3 { a = 5; Ok(x) } else if k == 2 { b = 7; Err(3u8) } else { a = 9; Ok(x + b) };
    match r { Ok(v) => (v + a, b), Err(3) => (a, b), Err(_) => unsafe { unreachable_unchecked() } }
}
#[inline(never)] fn known(x: Option<u32>, y: u32) -> u32 { if x.is_none() { unsafe { unreachable_unchecked() } } let z = if y > 4 { x.unwrap_or(99) } else { 1 }; z + x.unwrap() }
#[inline(never)] fn looped(v: &[Option<u32>]) -> u32 { let mut n = 0; for x in v { n = n * 3 + unsafe { x.unwrap_unchecked() }; if n > 1000 { n -= 1000; } } n }
#[inline(always)] fn assume(b: bool) { if !b { unsafe { unreachable_unchecked() } } }
#[inline(never)] fn assumed(a: &[u8], i: usize) -> u8 { assume(i < a.len()); let mut r = a[i]; if i > 0 { r += 1; assume(r != 0); } r }
fn main() {
    println!("{} {} {} {}", next(4), sum(-3, 9), sum(5, 5), back(-100, 27));
    let mut n = 0; println!("{} {n}", ptr(Some(&8), &mut n)); println!("{n}");
    println!("{:?} {:?}", [0, 1, 2].map(|k| kinds(black_box(k), 9)), [0, 1, 2, 3, 4, 5].map(|k| arms(black_box(k), 9)));
    println!("{} {} {}", known(Some(3), 4), known(Some(3), 5), looped(&[Some(900), Some(4), Some(77)]));
    println!("{} {}", assumed(&[1, 2, 3], 0), assumed(&[1, 2, 3], 2));
    let mut t = 0u64; for i in i32::MAX - 3..i32::MAX { t += i as u64; } for i in -5i8..=i8::MAX { t += i as u64 & 255; } println!("{t} {}", (i64::MIN..i64::MIN + 9).map(|x| x ^ i64::MIN).sum::<i64>());
}
