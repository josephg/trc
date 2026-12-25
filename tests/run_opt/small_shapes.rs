// What makes wasm programs small, and the folds behind it: jumps as `if` and `else`, operands that are pushed early, unions as locals,
// orders of atomics that are constants, casts there and back, how far a pointer is, fns with the same code.
use std::hint::black_box;
use std::mem::{ManuallyDrop, MaybeUninit};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicU8, Ordering};

#[inline(never)]
fn nested(a: i32, b: i32, c: bool) -> i32 {
    let mut r = 0;
    if a > 0 {
        if b > 0 { if c { r += 1 } } else { r -= 10; if c { return r - a } }
        r += a;
    } else if b == 0 {
        if !c { r = 7 } else { r = 8 }
    }
    while r < 100 { if r % 3 == 0 { r += b.abs() + 1 } else if c { break } else { r += 40 } }
    if (a < b) == c { r } else { -r }
}
#[inline(never)]
fn many_ends(x: u32) -> &'static str {
    match x { 0 => return "zero", 1 | 2 => if x == 1 { return "one" }, 3..=9 => return "few", _ => {} }
    if x > 100 { return "many" }
    "some"
}
#[inline(never)]
fn order(v: &mut [u32], i: usize) -> u32 {
    // The right side is computed first, and changes what the left one reads.
    let old = v[i];
    v[i] = { v[i + 1] += 1; v[i + 1] * 2 };
    let k = v[i] - { v[i] = 5; 3 } + v[i];
    old + k
}

union Pun { f: f32, u: u32 }
#[inline(never)]
fn uninit(n: u32) -> u64 {
    let mut p = MaybeUninit::<(u32, u32)>::uninit();
    unsafe { p.as_mut_ptr().write((n, n + 1)); }
    let q = p;
    let (a, b) = unsafe { q.assume_init() };
    let s = ManuallyDrop::new([a, b]);
    let mut c = MaybeUninit::<char>::uninit();
    c.write(char::from_digit(n % 10, 10).unwrap());
    let r: MaybeUninit<&u32> = MaybeUninit::new(&s[1]);
    unsafe { (a + *r.assume_init()) as u64 * c.assume_init() as u64 + Pun { f: 1.5 }.u as u64 }
}

fn atomics() {
    let (a, b, c, d) = (AtomicU32::new(5), AtomicU64::new(1 << 40), AtomicBool::new(false), AtomicU8::new(255));
    println!("{:?} {:?}", a.compare_exchange(5, 6, Ordering::SeqCst, Ordering::Relaxed), a.compare_exchange(5, 7, Ordering::AcqRel, Ordering::Acquire));
    println!("{:?} {:?}", b.compare_exchange(1 << 40, 3, Ordering::Release, Ordering::Relaxed), b.compare_exchange(4, 5, Ordering::Acquire, Ordering::SeqCst));
    println!("{:?} {:?}", c.compare_exchange(false, true, Ordering::Relaxed, Ordering::Relaxed), d.compare_exchange(255, 0, Ordering::SeqCst, Ordering::SeqCst));
    // Not a constant.
    let o = if black_box(true) { Ordering::SeqCst } else { Ordering::Relaxed };
    println!("{:?} {a:?} {b:?} {c:?} {d:?}", a.compare_exchange(6, 9, o, Ordering::Relaxed));
}

#[inline(never)]
fn casts(x: i32, y: i8, z: u32) -> [i64; 6] {
    [x as u32 as i32 as i64, y as i64 as i8 as i64, (y as u8 as i8) as i64, (z as u8 as i8) as i64, (x as i64 as u64 as i32) as i64, (z as i32 as i64) as u32 as i64]
}
#[inline(never)]
fn compared(a: u32, b: u32) -> [bool; 5] {
    let o = a.cmp(&b);
    [o.is_lt(), o == std::cmp::Ordering::Greater, Some(o).is_none(), a.partial_cmp(&b).is_some_and(|o| o.is_ge()), (o as i8 as u8) == 254]
}
#[inline(never)]
fn far(s: &str, n: usize) -> (usize, usize, bool) {
    let (p, l) = (s.as_ptr(), s.len());
    let q = p.wrapping_add(l);
    let r = p.wrapping_sub(n);
    (q as usize - p as usize, (p as usize).wrapping_sub(r as usize), q == p)
}
#[inline(never)]
fn known(v: &mut (Option<Box<u32>>, u32)) -> u32 {
    // What was stored is known behind the test.
    v.1 = 3;
    if let Some(b) = &mut v.0 { **b += v.1; v.1 = **b; }
    v.1
}

#[inline(never)]
fn same<T: Copy>(v: &[T], i: usize) -> Option<T> { let mut k = 0; for (j, x) in v.iter().enumerate() { k += j; if k >= i { return Some(*x) } } None }

fn main() {
    for a in [-1, 0, 2] { for b in [-3, 0, 4] { println!("{} {}", nested(a, b, true), nested(a, b, false)); } }
    for x in [0, 1, 2, 5, 50, 500] { print!("{} ", many_ends(x)); }
    let mut v = [1, 2, 3];
    println!("{} {v:?} {}", order(&mut v, 1), uninit(black_box(42)));
    atomics();
    println!("{:?} {:?}", casts(-5, -7, 0xffff_ff80), casts(i32::MIN, 127, u32::MAX));
    println!("{:?} {:?} {:?}", compared(1, 2), compared(2, 2), compared(3, 2));
    println!("{:?} {:?}", far("abc", 9), far("", 0));
    println!("{} {}", known(&mut (Some(Box::new(4)), 0)), known(&mut (None, 0)));
    println!("{:?} {:?} {:?}", same(&[1u32, 2, 3, 4], 3), same(&[-1i32, -2], 1), same(&['a', 'b', 'c'], 9));
}
