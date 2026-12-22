// Patterns of wide and floating types: values, ranges, constants, alternatives; exhaustive ones without `_`.
extern "C" { fn putchar(c: i32) -> i32; fn exit(c: i32) -> !; }
fn p(mut n: u32) { let mut b = [0u8; 10]; let mut i = 0; loop { b[i] = (n % 10) as u8 + 48; i += 1; n /= 10; if n == 0 { break; } } while i > 0 { i -= 1; unsafe { putchar(b[i] as i32); } } unsafe { putchar(10); } }
const BIG: u128 = 1 << 100; const NEG: i128 = -(1 << 90); const INF: f32 = 1.0 / 0.0; const PI: f64 = 3.25; const Z: f32 = -0.0;
#[derive(PartialEq, Clone, Copy)] struct Q { a: i128, b: f32 }
const Q0: Q = Q { a: -7, b: 1.5 };
fn u(x: u128) -> u32 { match x { 0 => 0, 1..=9 => 1, 10..18446744073709551616 => 2, 18446744073709551616..=0x7fff_ffff_ffff_ffff_ffff_ffff_ffff_ffff => { if x == BIG { 33 } else { 3 } } 0x8000_0000_0000_0000_0000_0000_0000_0000.. => 4 } }
fn i(x: i128) -> u32 { match x { i128::MIN..=-1 if x == NEG => 9, NEG => 8, ..0 => 1, 0 => 2, 1..=i128::MAX => 3 } }
fn c(x: u128) -> u32 { match x { BIG => 1, u128::MAX => 2, 3 | 4 | 77 => 3, 5..BIG => 4, _ => 5 } }
fn t(x: (u128, bool)) -> u32 { match x { (0..=5, true) => 1, (6.., true) => 2, (..=99, false) => 3, (100..=u128::MAX, false) => 4 } }
fn f(x: f64) -> u32 { match x { PI => 1, 0.0 => 2, 1.0..2.0 => 3, -1e300..=-2.5 => 4, 1e10.. => 5, ..=-1e301 => 6, _ => 7 } }
fn g(x: f32) -> u32 { match x { Z => 1, 0.1 => 2, INF => 3, 16777217.0 => 4, _ => 5 } }
fn q(x: &Q) -> u32 { match *x { Q0 => 1, Q { a: 1..=3, b: 2.0 } => 2, Q { a, b: 2.0 } => a as u32, _ => 3 } }
fn o(x: Option<i128>) -> u32 { match x { Some(..=-5) => 1, None => 2, Some(-4..) => 3 } }
fn r(x: &[u128]) -> u32 { match x { [] => 0, [1, ..] => 1, [.., 2] => 2, [0 | 3.., ..] | [2, ..] => 3 } }
fn main() {
    { let l = [0, 9, 10, u64::MAX as u128, u64::MAX as u128 + 1, BIG, i128::MAX as u128, 1 << 127, u128::MAX, 4, 77, 5]; let mut k = 0; while k < 12 { let x = l[k]; k += 1; p(u(x)); p(c(x)); p(t((x, true))); p(t((x, false))); } }
    { let l = [i128::MIN, NEG, -1, 0, 1, i128::MAX, -5, -4]; let mut k = 0; while k < 8 { let x = l[k]; k += 1; p(i(x)); p(o(Some(x))); } }
    p(o(None));
    { let l = [3.25, 0.0, -0.0, 1.0, 1.99, 2.0, -2.5, -1e300, 1e10, 1.0 / 0.0, -1.0 / 0.0, 0.0 / 0.0, -2.4]; let mut k = 0; while k < 13 { let x = l[k]; k += 1; p(f(x)); } }
    { let l = [0.0, 0.1, INF, 16777216.0, 7.5, 0.0 / 0.0]; let mut k = 0; while k < 6 { let x = l[k]; k += 1; p(g(x)); } }
    p(q(&Q0)); p(q(&Q { a: 2, b: 2.0 })); p(q(&Q { a: 44, b: 2.0 })); p(q(&Q { a: -7, b: 1.25 }));
    p(r(&[])); p(r(&[1, 5])); p(r(&[7, 2])); p(r(&[2, 0])); p(r(&[u128::MAX])); p(r(&[0]));
    let late = |v| match v { 3 => 1u32, -4..=2 => 2, _ => 3 }; let w: i128 = -3; p(late(w));
    let fl = |v| match v { 0.1 => 1u32, 1.0..=2.0 => 2, _ => 3 }; let w: f32 = 0.1; p(fl(w));
    unsafe { exit(0) }
}
