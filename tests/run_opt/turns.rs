// Loops whose test comes to their end: with `continue`, with several ways out, one in another, with a value from before the loop in the test, and none at all.
use std::process::exit;
#[inline(never)] fn skip(v: &[i32]) -> i32 { let mut s = 0; for x in v { if *x % 3 == 0 { continue; } if *x > 90 { break; } s += *x; } s }
#[inline(never)] fn nest(v: &[i32], w: &[i32]) -> i32 { let mut s = 0; for x in v { for y in w { if y > x { continue; } s += x - y; } } s }
#[inline(never)] fn until(v: &[u8], end: *const u8) -> usize { let mut p = v.as_ptr(); let mut n = 0; while p != end { n += unsafe { *p } as usize; p = unsafe { p.add(1) }; if n & 1 == 0 { continue; } n += 1; } n }
#[inline(never)] fn label(v: &[i32]) -> i32 { let mut s = 0; 'a: for x in v { let mut k = 0; while k < *x { if k * k > 20 { continue 'a; } if s > 1000 { break 'a; } s += k; k += 1; } s += 100; } s }
#[inline(never)] fn twice(mut a: u64, n: u64) -> u64 { let mut k = 0; while k < n { let b = a.wrapping_mul(7); a = b ^ (b >> 3); k += 1; if a & 3 == 0 { continue; } a = a.wrapping_add(k); } a }
#[inline(never)] fn nulls(v: &[Option<&i32>]) -> i32 { let mut s = 0; for x in v { match x { Some(y) => s += **y, None => s += 1000 } } s }
#[inline(never)] fn chain(v: &[i32]) -> i32 { v.iter().filter(|x| **x % 2 == 1).zip(v.iter().rev().skip(1)).map(|(a, b)| a * b).sum() }
#[inline(never)] fn first<'a>(p: *const i32, v: &'a [i32]) -> Option<&'a i32> { if p.is_null() { None } else { v.first() } }
fn main() {
    let v = [5, 3, 8, 12, 7, 95, 4]; let w = [1, 6, 9]; let b = [1u8, 2, 3, 200, 77]; let e: [i32; 0] = [];
    println!("{} {} {}", skip(&v), skip(&e), skip(&v[..5]));
    println!("{} {} {}", nest(&v, &w), nest(&e, &w), nest(&v, &e));
    println!("{} {}", until(&b, b.as_ptr_range().end), until(&b, b.as_ptr()));
    println!("{} {}", label(&v), label(&e));
    println!("{} {}", twice(3, 10), twice(3, 0));
    println!("{} {}", nulls(&[Some(&3), None, Some(&4)]), nulls(&[]));
    println!("{} {}", chain(&v), chain(&e));
    println!("{:?} {:?} {:?}", first(std::ptr::null(), &v), first(&v[1], &v), first(&v[1], &e));
    exit(v.iter().take(3).sum::<i32>());
}
