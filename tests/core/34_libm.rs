// Functions of a libm: that of the target, on wasm one in core, whose last digits can be others than those of rustc's.
use std::hint::black_box;
extern "C" { fn putchar(c: i32) -> i32; }
fn hex(x: u64) { unsafe { for i in (0..16).rev() { let d = (x >> i * 4 & 15) as i32; putchar(if d < 10 { 48 + d } else { 87 + d }); } putchar(10); } }
fn d(x: f64) { hex(if x != x { 1 } else { x.to_bits() + (1 << 11) >> 12 }) } fn s(x: f32) { hex(if x != x { 1 } else { x.to_bits() as u64 + 8 >> 4 }) }
macro_rules! one { ($p:ident $x:ident: $($f:ident)*) => { $( $p(black_box($x).$f()); )* } }
macro_rules! two { ($p:ident $x:ident $y:ident: $($f:ident)*) => { $( $p(black_box($x).$f(black_box($y))); )* } }
fn main() {
    for x in [0.0f64, -0.0, 0.5, 1.0, -1.0, 1.5, 2.0, 3.7, -7.25, 1e-10, 123.456, 1e5, -98765.4321, 1e22, 1e300, 5e-324, 700.0, -745.1, 0.999, 2.5e-9, f64::INFINITY, f64::NEG_INFINITY, f64::NAN] {
        one! { d x: sin cos tan asin acos atan sinh cosh tanh asinh atanh exp exp2 exp_m1 ln ln_1p log2 log10 cbrt }
        if x >= 0.0 { one! { d x: acosh } }
        let (a, b) = x.sin_cos(); d(a); d(b);
        for y in [0.0f64, 1.0, -2.0, 0.5, 1.7, 1e9, f64::NEG_INFINITY] { two! { d x y: powf atan2 hypot log } }
    }
    for x in [0.0f32, -0.0, 0.5, 1.0, -1.0, 1.5, 2.0, 3.7, -7.25, 1e-10, 123.456, 1e5, -98765.4321, 1e22, 1e38, 1e-45, 88.0, -103.5, 0.999, f32::INFINITY, f32::NEG_INFINITY, f32::NAN] {
        one! { s x: sin cos tan asin acos atan sinh cosh tanh asinh atanh exp exp2 exp_m1 ln ln_1p log2 log10 cbrt }
        for y in [0.0f32, 1.0, -2.0, 0.5, 1.7, 1e9, f32::NEG_INFINITY] { two! { s x y: powf atan2 hypot log } }
    }
    d(black_box(3.0f64).mul_add(black_box(1.0 / 3.0), -1.0)); let f = f64::sqrt; d([0.25f64, 4.0].iter().map(|x| f(*x).ln()).sum());
}
