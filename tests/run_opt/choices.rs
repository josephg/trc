// Branches that only choose between values: with one arm or two, that set the same locals or others, whose values depend on each other, with tests of all kinds.
#[inline(never)] fn count(v: &[u32]) -> u32 { let mut n = 0; for x in v { if x % 3 == 0 { n += 1; } } n }
#[inline(never)] fn least(v: &[i32]) -> (i32, usize) { let (mut m, mut at) = (i32::MAX, 0); for (i, x) in v.iter().enumerate() { if *x < m { m = *x; at = i; } } (m, at) }
#[inline(never)] fn find(v: &[u64], k: u64) -> usize { let (mut lo, mut hi) = (0, v.len()); while lo < hi { let m = (lo + hi) / 2; if v[m] < k { lo = m + 1 } else { hi = m } } lo }
#[inline(never)] fn swap(mut a: u8, mut b: u8, c: bool) -> (u8, u8) { if c { let t = a; a = b; b = t; } (a, b) }
#[inline(never)] fn after(mut a: i64, mut b: i64) -> (i64, i64) { if a > b { a = b; b = a + 1; } else { b = a; a = b - 1; } (a, b) }
#[inline(never)] fn own(mut a: u16) -> u16 { if a > 7 { a = a.wrapping_sub(9); } else { a = !a; } a }
#[inline(never)] fn zero(a: u32, b: u32) -> u64 { let mut r = 0u64; if a == b { r = 0xffff_ffff_0000; } if a > b { r = 0; } r | 1 }
#[inline(never)] fn float(x: f64, y: f64) -> (u8, f64) { let mut r = (1, x); if x < y { r = (2, y); } if x != x { r.0 = 3; } r }
#[inline(never)] fn opt(x: Option<u32>, y: Option<&u32>) -> u32 { let a = match x { Some(v) => v, None => 7 }; let b = if let Some(v) = y { *v } else { a }; a.wrapping_mul(b) }
#[inline(never)] fn addr<'a>(x: &'a [u32; 4], y: &'a [u32; 4], i: usize, c: bool) -> &'a u32 { let p = if c { x } else { y }; &p[i & 3] }
#[inline(never)] fn many(a: u64, b: u64, c: u64, d: u64, e: u64, f: u64, g: u64) -> u64 {
    let (mut p, mut q, mut r, mut s, mut t, mut u, mut v, mut w) = (a, b, c, d, e, f, g, a ^ b);
    for i in 0..9 { if p > q { p = r; } if q < r { q = s ^ i; } if r > s { r = t; } else { s = u; } if t == u { v += 1; } if v > w { w = p; } else { u += 3; } t = t.rotate_left(9) ^ i; }
    p ^ q ^ r ^ s ^ t ^ u ^ v ^ w
}
#[inline(never)] fn checked(v: &[u8], i: usize) -> u8 { let mut n = 0; if i < v.len() { n = v[i]; } n }
#[inline(never)] fn drops(c: bool, n: &mut u32) -> usize { struct D<'a>(&'a mut u32); impl Drop for D<'_> { fn drop(&mut self) { *self.0 += 1; } } let mut k = 1; { let d = D(n); if c { k = 2; } drop(d); } if c { k += 4; } k }
#[inline(never)] fn steps(mut x: u64) -> u32 { let mut n = 0; while x != 1 { x = if x % 2 == 0 { x / 2 } else { 3 * x + 1 }; n += 1; } n }
#[inline(never)] fn shifts(a: u8, b: i16) -> (u8, i16) { let (mut x, mut y) = (a, b); if a & 1 == 0 { x = a << 3; } else { x = a % 16; } if b < -4000 { y = b >> 5; } if a > 100 { y = b / 4; } (x, y) }
#[inline(always)] fn pick(c: bool, a: u32, b: u32) -> u32 { if c { a } else { b } }
#[inline(never)] fn known(a: u32) -> u32 { pick(true, a, 1) + pick(false, 2, a) + pick(a > 3, pick(a > 9, 5, 6), 4) }
fn main() {
    let mut s = 1u64; let mut r = || { s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407); (s >> 33) as u32 };
    let v: Vec<u32> = (0..1000).map(|_| r()).collect(); let w: Vec<i32> = v.iter().map(|x| (*x ^ 0x40000000) as i32).collect();
    let mut z: Vec<u64> = v.iter().map(|x| *x as u64).collect(); z.sort();
    println!("{} {:?} {}", count(&v), least(&w), (0..100).map(|i| find(&z, v[i] as u64)).sum::<usize>());
    println!("{:?} {:?} {:?} {:?}", swap(1, 2, true), swap(1, 2, false), after(3, 4), after(4, 3));
    println!("{} {} {} {} {}", own(3), own(8), zero(1, 1), zero(1, 2), zero(2, 1));
    println!("{:?} {:?} {:?}", float(1.0, 2.0), float(2.0, 1.0), float(f64::NAN, 1.0));
    println!("{} {} {}", opt(Some(3), Some(&4)), opt(None, None), opt(None, Some(&2)));
    println!("{} {}", addr(&[1, 2, 3, 4], &[5, 6, 7, 8], 6, true), addr(&[1, 2, 3, 4], &[5, 6, 7, 8], 3, false));
    println!("{}", (0..50).fold(0u64, |a, i| a.rotate_left(1) ^ many(r() as u64, r() as u64, r() as u64, i, r() as u64, i, r() as u64)));
    println!("{} {}", checked(&[1, 2], 1), checked(&[1, 2], 2)); let mut n = 0; println!("{} {} {n}", drops(true, &mut n), { let mut m = 0; drops(false, &mut m) });
    println!("{} {}", null::get(std::ptr::null()), null::get(&6)); println!("{}", null::shared(&Default::default()));
    println!("{:?} {:?}", (1..20).map(steps).collect::<Vec<_>>(), (0..9).map(|i| shifts(i * 31, i as i16 * -3000)).collect::<Vec<_>>());
    println!("{} {} {}", known(1), known(5), known(11));
    println!("{}", "The Quick É 9".chars().map(|c| c.to_ascii_lowercase()).chain("aZ".chars().map(|c| c.to_ascii_uppercase())).collect::<String>());
}
/// The arm that is not taken knows that the pointer is not null, and that must not get out of it.
mod null {
    #[inline(always)] unsafe fn as_ref<'a>(p: *const u32) -> Option<&'a u32> { if p.is_null() { None } else { Some(unsafe { &*p }) } }
    #[inline(never)] fn other() -> &'static u32 { &5 }
    #[inline(never)] pub fn shared(p: &std::sync::atomic::AtomicPtr<u32>) -> &u32 { match unsafe { p.load(std::sync::atomic::Ordering::Acquire).as_ref() } { Some(x) => x, None => other() } }
    #[inline(never)] pub fn get<'a>(p: *const u32) -> &'a u32 { match unsafe { as_ref(p) } { Some(x) => x, None => other() } }
}
