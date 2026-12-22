// Constants computed by `const fn` with floats and 128-bit numbers.
extern "C" { fn exit(c: i32) -> !; }
const fn half(x: f64) -> f64 { x / 2.0 }
const fn f32s(x: f32, n: i32) -> f32 { let mut r = 1.0; let mut i = 0; while i < n { r = r * x; i += 1; } r }
const fn mulmod(a: u128, b: u128, m: u128) -> u128 { a % m * (b % m) % m }
const fn pow(mut b: u128, mut e: u32, m: u128) -> u128 { let mut r = 1; while e > 0 { if e & 1 == 1 { r = mulmod(r, b, m); } b = mulmod(b, b, m); e >>= 1; } r }
const fn neg(x: i128) -> i128 { if x < 0 { -x } else { x - (1 << 100) } }
const fn swap(p: (i128, f32, u8)) -> (u8, f32, i128) { (p.2, -p.1, p.0 / -3) }
const fn rem(a: f64, b: f64) -> f64 { a % b }
const fn to(x: f64) -> (u8, i128, u64, f32) { (x as u8, x as i128, x as u64, x as f32) }
const fn arr(x: [u128; 3]) -> u128 { let mut i = 0; let mut s = 0; while i < 3 { s += x[i]; i += 1; } s }
const fn gen<T: Copy>(a: T, b: T, first: bool) -> T { if first { a } else { b } }
const fn cmp(a: f64, b: f64) -> u8 { (a < b) as u8 | (a > b) as u8 * 2 | (a == b) as u8 * 4 | (a != b) as u8 * 8 }
const fn deep(n: u32) -> u128 { if n == 0 { 1 } else { deep(n - 1) * 3 } }
const H: f64 = half(5.0);
const F: f32 = f32s(1.1, 7);
const P: u128 = pow(3, 200, (1 << 61) - 1);
const N: [i128; 2] = [neg(-7), neg(5)];
const S: (u8, f32, i128) = swap((100, 2.5, 9));
const R: f64 = rem(-7.25, 2.0);
const T: (u8, i128, u64, f32) = to(-3.7e10);
const A: u128 = arr([1, 1 << 90, 3]);
const G: (f64, i128, f32) = (gen(1.5, 2.5, false), gen(-1, 1 << 80, true), gen(0.5f32, 1.5, true));
const NAN: f64 = 0.0 / 0.0;
const C: [u8; 3] = [cmp(1.0, 2.0), cmp(NAN, NAN), cmp(0.0, -0.0)];
static D: u128 = deep(70);
const NT: u8 = [!5 >> 1, 1u8][0];
const LEN: usize = half(9.0) as usize;
static Z: [f32; LEN] = [half(0.5) as f32; LEN];
fn run(n: u32) { let v = n;
    let ok = [H == half(5.0 + (v - 3) as f64), F == f32s(1.1, v as i32 + 4), P == pow(v as u128, 200, (1 << 61) - 1), N[0] == neg(-4 - v as i128) && N[1] == neg(v as i128 + 2),
        S.0 == 9 && S.1 == -2.5 && S.2 == -33, R == rem(-7.25, (v - 1) as f64), T.0 == 0 && T.1 == -37000000000 && T.2 == 0 && T.3 == -3.7e10,
        A == (1 << 90) + 4, G.0 == 2.5 && G.1 == -1 && G.2 == 0.5, NAN != NAN, C[0] == 9 && C[1] == 8 && C[2] == 4, D == deep(67 + v), NT == 125, Z.len() == 4 && Z[3] == 0.25];
    let mut i = 0; while i < ok.len() { if !ok[i] { unsafe { exit(i as i32 + 1) } } i += 1; }
}
fn main() { run(3) }
