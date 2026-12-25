// `f16` and `f128`: literals, arithmetic, comparisons, casts, constants, patterns, layout, calls, methods; bits as rustc's program has them.
// other bytes without images: `f128::floor` calls `floorf128` of a crate that is made after core, so its image has the longer form of the call.
#![feature(f16, f128, core_intrinsics, core_float_math)] #![allow(internal_features)]
use std::hint::black_box as bb;
#[derive(Clone, Copy, Debug, PartialEq, PartialOrd, Default)] struct P { a: u8, h: f16, q: f128, b: f16 }
#[derive(Clone, Copy)] enum E { H(f16), Q(f128), N }
const PI: f128 = 3.14159265358979323846264338327950288419716939937510582097494459230781640628620899; const THIRD: f128 = 1.0 / 3.0; const H: f16 = 1.0 / 3.0;
static S: [f16; 4] = [0.1, -2.5, 65504.0, 5.9604644775390625e-8]; static Q: [f128; 3] = [0.1, -2.5e-4000, f128::MAX];
const SUM: f128 = { let mut s = 0.0; let mut i = 0; while i < 10 { s += 0.1f128 * i as f128; i += 1; } s }; const LESS: bool = PI < 4.0 && H > 0.25 && !(f128::NAN == f128::NAN);
const CASTS: (i32, u8, i128, f64, f16, f128) = (PI as i32 * 100, -1.0f128 as u8, -7.9f128 as i128, PI as f64, 1e10f64 as f16, i128::MIN as f128);
fn h(x: f16) -> String { format!("{:04x}", if x.is_nan() { 0x7e00 } else { x.to_bits() }) } fn q(x: f128) -> String { format!("{:032x}", if x.is_nan() { 0x7fff8 << 108 } else { x.to_bits() }) }
fn mean<T: std::ops::Add<Output = T> + std::ops::Div<Output = T> + Copy + From<u8>>(l: &[T]) -> T { let mut s = T::from(0); let mut n = T::from(0); for x in l { s = s + *x; n = n + T::from(1); } s / n }
fn many(a: f16, b: f128, c: u8, d: f128, e: f16, f: f64, g: f128, i: f16) -> (f128, f16) { ((a as f128 + b) * d - g / c as f128, e * i - f as f16) }
fn kind(x: f16) -> u32 { match x { 0.0 => 0, 1.0..=2.0 => 1, f16::INFINITY => 2, ..-1.0 => 3, _ => 4 } } fn kindq(x: f128) -> u32 { match x { 0.0 => 0, 1.0..=2.0 => 1, f128::INFINITY => 2, ..-1.0 => 3, PI => 5, _ => 4 } }
// rustc takes the routines for `long double` of macOS for these, and those are for 64 bits.
fn rem(a: f128, b: f128) -> String { if cfg!(target_vendor = "apple") { String::new() } else { q(a % b) } }
fn c(a: f128, b: f16) -> f128 { a * b as f128 }
fn main() {
    println!("{} {} {} {}", size_of::<f16>(), align_of::<f128>(), size_of::<P>(), size_of::<Option<f128>>());
    println!("{} {} {} {LESS} {} {}", q(PI), q(THIRD), h(H), q(SUM), q(f128::EPSILON)); let k = CASTS; println!("{} {} {} {} {} {}", k.0, k.1, k.2, k.3, h(k.4), q(k.5));
    println!("{:?} {:?}", S.map(h), Q.map(q));
    let hs = [0.0f16, -0.0, 1.0, -1.0, 0.1, 1.5, 3.0, 1000.0, 65504.0, 6e-8, 6.1e-5, f16::INFINITY, f16::NEG_INFINITY, f16::NAN];
    for a in hs { let a = bb(a); print!("{} {} {} {} {} {} {}: ", h(-a), q(a as f128), a as f32, a as f64, a as i32, a as u8, kind(a)); for b in hs { let b = bb(b); print!("{} {} {} {} {} {}{}{}{}{}{} ", h(a + b), h(a - b), h(a * b), h(a / b), h(a % b), (a == b) as u8, (a != b) as u8, (a < b) as u8, (a <= b) as u8, (a > b) as u8, (a >= b) as u8); } println!(); }
    let qs = [0.0f128, -0.0, 1.0, -1.0, 0.1, 1.5, 3.0, 1e30, -1e-4940, f128::MAX, f128::MIN_POSITIVE, 6.5e-4966, PI, 1e20, f128::INFINITY, f128::NEG_INFINITY, f128::NAN];
    for a in qs { let a = bb(a); print!("{} {} {} {} {} {} {} {} {} {}: ", q(-a), h(a as f16), a as f32, a as f64, a as i32, a as u8, a as i64, a as u128, a as i128, kindq(a)); for b in qs { let b = bb(b); print!("{} {} {} {} {} {}{}{}{}{}{} ", q(a + b), q(a - b), q(a * b), q(a / b), rem(a, b), (a == b) as u8, (a != b) as u8, (a < b) as u8, (a <= b) as u8, (a > b) as u8, (a >= b) as u8); } println!(); }
    for i in [0i128, 1, -1, 65519, 65520, i64::MAX as i128, i128::MIN, i128::MAX, 1 << 113 | 1, 3 << 112 | 1] { let i = bb(i); println!("{} {} {} {} {} {} {} {}", q(i as f128), q(i as u128 as f128), q(i as i32 as f128), q(i as u8 as f128), h(i as i64 as f16), h(i as i32 as f16), h(i as u64 as f16), h(i as u8 as f16)); }
    for d in [0.1f64, 65519.99, 65520.0, 2.98e-8, 2.9802322387695312e-8, 1e-300, f64::MAX, f64::NAN] { let d = bb(d); println!("{} {} {} {}", h(d as f16), q(d as f128), h(d as f32 as f16), q(d as f32 as f128)); }
    // The type of a literal, or of a variable, that is known only later.
    let x = 1.1; let y = x * 3.0 + 0.7; let z: f128 = y; println!("{}", q(z)); let x = 1.1; let y = x * 3.0 + 0.7; println!("{}", h({ let z: f16 = y; z })); let mut l = vec![]; for i in 0..3 { l.push(0.1); if i == 9 { l.push(1f128); } } println!("{}", q(l[2])); println!("{} {}", q(0.1 as f128), q(-0.1 as f128));
    let mut a = 1.0f16; a += 0.5; a *= 3.0; a -= 0.25; a /= 2.0; a %= 1.5; let mut b = 1.0f128; b += 0.5; b *= 3.0; b -= 0.25; b /= 2.0; println!("{} {}", h(a), q(b));
    println!("{} {}", h(mean(&[1.5f16, 2.5, 0.1])), q(mean(&[1.5f128, 2.5, 0.1]))); let r = many(1.5, 2.5, 3, 4.5, 5.5, 6.5, 7.5, 8.5); println!("{} {} {}", q(r.0), h(r.1), q(c(1.5, 2.5)));
    let p = P { a: 1, h: 1.5, q: 0.1, b: -2.0 }; let p2 = P { q: 0.2, ..p }; println!("{} {:?} {} {}", p == p2, p.partial_cmp(&p2), q(p2.q), h(P::default().h));
    for e in [E::H(1.5), E::Q(2.5), E::N] { println!("{}", match e { E::H(x) => h(x + 1.0), E::Q(x) => q(x + 1.0), E::N => "-".into() }); }
    let f = |x: f128| move |y: f16| x + y as f128; println!("{}", q(f(0.1)(0.5))); println!("{:?}", (1..5).map(|i| q(1.0 / i as f128)).collect::<Vec<_>>());
    let a = bb(-2.7f16); println!("{} {} {} {} {} {} {} {} {}", h(a.abs()), h(a.floor()), h(a.ceil()), h(a.trunc()), h(a.round()), h((-a).sqrt()), h(a.mul_add(1.5, 0.1)), h(a.powi(3)), h(a.max(1.0)));
    let a = bb(-2.7f128); if !cfg!(target_vendor = "apple") { println!("{} {} {} {} {} {} {} {} {}", q(a.abs()), q(a.floor()), q(a.ceil()), q(a.trunc()), q(a.round()), q((-a).sqrt()), q(a.mul_add(1.5, 0.1)), q(a.powi(3)), q(a.min(1.0))); }
    println!("{:?} {:?} {:?} {:?} {}", bb(1.0f16).total_cmp(&-0.5), bb(1.0f128).total_cmp(&f128::NAN), bb(1.5f128).classify(), bb(1e-7f16).classify(), h(bb(7.0f16).rem_euclid(-2.5))); println!("{:?} {} {:?}", bb(1.5f16), bb(0.1f16), "1.5e2".parse::<f16>());
    println!("{} {} {}", q(bb(2.0f32).into()), q(bb(2.5f64).into()), h(1u8.into())); println!("{:?}", 1.5f128.to_le_bytes()); println!("{}", std::any::type_name::<(f16, f128)>());
}
