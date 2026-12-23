#![feature(f16, f128)]
use std::hint::black_box as bb;
trait T { const C: Self; fn k(self) -> u32; } impl T for f16 { const C: f16 = 1.5; fn k(self) -> u32 { self as u32 } } impl T for f128 { const C: f128 = 2.5; fn k(self) -> u32 { (self * 2.0) as u32 } }
fn g<X: T + Copy + PartialOrd>(x: X) -> (u32, bool, X) { (x.k(), x < X::C, X::C) }
struct S<const N: usize> { a: [f128; N], b: [f16; N] }
#[repr(C)] struct R { a: u8, b: f16, c: u8, d: f128, e: f16 }
#[derive(Clone, Copy)] union U { h: f16, b: [u8; 2], q: f128 }
static mut ACC: f128 = 0.0;
fn sum(l: &[f16]) -> f32 { l.iter().map(|x| *x as f32).sum() }
fn sort(l: &mut Vec<f128>) { l.sort_by(|a, b| b.partial_cmp(a).unwrap()); }
fn dynf(f: &dyn Fn(f16, f128) -> f128) -> f128 { f(2.0, 0.25) }
fn opt(x: Option<f16>) -> Option<f128> { let y = x?; Some(y as f128 * y as f128) }
fn main() {
    println!("{:?} {:?}", { let r = g(1.0f16); (r.0, r.1, r.2 as f32) }, { let r = g(3.0f128); (r.0, r.1, r.2 as f64) });
    let mut s = S::<3> { a: [0.5; 3], b: [1.0, 2.0, 3.0] }; for i in 0..3 { s.a[i] += s.b[i] as f128; s.b[i] *= 2.0; } println!("{:?} {}", s.a.map(|x| x as f64), sum(&s.b));
    println!("{} {} {} {}", size_of::<R>(), std::mem::offset_of!(R, d), std::mem::offset_of!(R, e), align_of::<R>()); let r = R { a: 1, b: 2.0, c: 3, d: 4.0, e: 5.0 }; println!("{}", (r.a as f128 + r.b as f128 + r.c as f128 + r.d + r.e as f128) as f64);
    let u = U { b: [0, 0x3c] }; println!("{} {}", unsafe { u.h } as f32, size_of::<U>()); unsafe { ACC += 1.5; ACC = ACC * ACC; println!("{}", *&raw const ACC as f64); }
    let mut l: Vec<f128> = vec![1.0, 3.0, -2.0, 0.5]; sort(&mut l); println!("{:?}", l.iter().map(|x| *x as f32).collect::<Vec<_>>()); let k = 3.0f128; println!("{}", dynf(&|a, b| a as f128 * b + k) as f64); println!("{:?} {:?}", opt(Some(1.5)).map(|x| x as f64), opt(None).map(|x| x as f64));
    let b: Box<f128> = Box::new(bb(7.0)); println!("{}", *b as i64); let f: fn(f128) -> f16 = |x| x as f16; println!("{}", f(1.25) as f64); let mut a = [bb(1.0f16); 5]; a[bb(2)] = -a[1]; println!("{:?}", a.map(|x| x as i8));
    let c = std::cell::Cell::new(1.0f128); c.set(c.get() + 1.0); println!("{}", c.get() as u8);
    let (mut x, mut n) = (1.0f128, 0); while x + 1.0 != x { x *= 2.0; n += 1; } println!("{n}"); let (mut x, mut n) = (1.0f16, 0); while x + 1.0 != x { x *= 2.0; n += 1; } println!("{n}");
    const V: [f16; 3] = [1.0 / 3.0, f16::MAX, -0.0]; const M: f128 = f128::MAX / 2.0 + 1.0; println!("{:?} {:x} {}", V.map(f16::to_bits), M.to_bits(), const { (0.1f128 + 0.2f128 == 0.3f128) as u8 }); println!("{}", if let 0.5..1.5 = bb(1.0f16) { "in" } else { "out" });
    let v = match bb(2.0f128) { x if x < 1.0 => 1, 1.0..2.0 => 2, 2.0 => 3, _ => 4 }; println!("{v} {}", bb(1e3f128) as f16 as f32);
    println!("{:?}", (bb(300.0f16) as u8, bb(f16::NAN) as i32, bb(-1e30f128) as i64, bb(1e30f128) as f32, true as u8 as f16 as f32, 'a' as u8 as f128 as f64));
}
