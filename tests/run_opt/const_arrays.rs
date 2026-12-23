// Arrays of constants: data that is copied, or read where it is if nobody writes to the copy.
extern "C" { fn putchar(c: i32) -> i32; }
fn n(x: u32) { if x > 9 { n(x / 10); } unsafe { putchar(48 + (x % 10) as i32); } }
fn p(x: u32) { n(x); unsafe { putchar(10); } }
#[inline(never)] fn id<T>(x: T) -> T { x }
#[derive(Clone, Copy)] struct V { x: f32, y: f64, z: i8 }
#[derive(Clone, Copy)] struct W { a: u8, b: u64, c: (u16, bool), d: char }
#[inline(never)] fn read(i: usize) -> u32 { let t = [1u32, 20, 300, 4000, 50000]; t[i] + t[1] }
#[inline(never)] fn write(i: usize) -> u32 { let mut t = [1u32, 2, 3, 4, 5]; t[i] += 7; t[0] + t[1] * 10 + t[2] * 100 }
#[inline(never)] fn twice(i: usize) -> u32 { let mut s = 0; for k in 0..3 { let mut t = [1u32, 2, 3, 4, 5]; t[i] += k; s += t[i]; } s }
#[inline(never)] fn each() -> u32 { let mut s = 0; for (a, b) in [(1, 2), (3, 4), (5, 6), (7, 8)] { s = s * 3 + a * b; } s }
#[inline(never)] fn floats(i: usize) -> i64 { let t = [1.5, -2.25, 0.0, -0.0, 1e10]; let u: [f32; 5] = [1.5, -2.25, 0.5, 1e3, 3.0]; (t[i] * 4.0) as i64 + (u[i] * 4.0) as i64 }
#[inline(never)] fn structs(i: usize) -> u32 { let t = [V { x: 1.5, y: 2.5, z: -3 }, V { x: 2.5, y: 3.5, z: 4 }]; let u = [W { a: 1, b: 1 << 40, c: (7, true), d: 'x' }, W { a: 2, b: 9, c: (8, false), d: 'y' }]; (t[i].x * 2.0) as u32 + (t[i].y * 2.0) as u32 + (t[i].z + 5) as u32 + u[i].a as u32 + (u[i].b >> (40 * (1 - i))) as u32 + u[i].c.0 as u32 + u[i].c.1 as u32 + u[i].d as u32 }
#[inline(never)] fn nested(i: usize, j: usize) -> u32 { let t = [[1u8, 2, 3], [4, 5, 6], [7, 8, 9]]; let k = id(5); let u = [[1, 2, 3, 4], [k, k, k, k], [5, 6, 7, 8]]; t[i][j] as u32 * 100 + u[i][j] }
#[inline(never)] fn strs(i: usize) -> u32 { let t = ["a", "bcd", "ef", "ghijk"]; let u: [&[u8]; 4] = [b"xy", b"z", b"", b"abc"]; let r = [&1, &2, &3, &4]; t[i].len() as u32 * 100 + t[i].as_bytes()[0] as u32 + u[i].len() as u32 * 1000 + *r[i] }
#[inline(never)] fn small(i: usize) -> i64 { let t = [-1i8, 2, -3, 127, -128]; let u = [u64::MAX, 1, 2, 3, i64::MIN as u64]; let w = [u128::MAX, 5, 1 << 100, 7]; t[i] as i64 + (u[i] >> 60) as i64 + (w[i & 3] >> 98) as i64 }
#[inline(never)] fn gives(k: u32) -> [u32; 6] { if k == 0 { return [1, 2, 3, 4, 5, 6]; } [k, 2, 3, 4, 5, 6] }
#[inline(never)] fn depth(d: u32, up: *const [u32; 4]) -> bool { let t = [1u32, 2, 3, 4]; let q = &t as *const [u32; 4]; q != up && (d == 0 || depth(d - 1, q)) }
#[inline(never)] fn apart() -> bool { let a = [1u32, 2, 3, 4]; let b = [1u32, 2, 3, 4]; (&a as *const [u32; 4]) != (&b as *const [u32; 4]) }
#[inline(never)] fn gen<T: Copy>(x: T, i: usize) -> (T, u32) { let t = [x, x, x, x]; let u = [9u32, 8, 7, 6, 5]; (t[i], u[i]) }
#[inline(never)] fn clos(i: usize) -> u32 { let t = [5u32, 6, 7, 8]; let f = |j: usize| { let u = [1u32, 2, 3, 4]; t[j] * 10 + u[j] }; let mut m = [1u32, 1, 1, 1]; let mut g = || m[i] += 5; g(); f(i) + m[i] * 100 }
#[inline(never)] fn effects() -> u32 { let mut c = 1; let t = [1, { c = 5; 2 }, 3, 4, { c += 1; 5 }]; let mut v = (1, 2); let w = [1, 2, { v.0 = 7; v.1 = 8; 3 }, 4, 5]; t[id(1)] + c * 10 + v.0 * 100 + v.1 * 1000 + w[2] * 10000 }
struct S { t: [u16; 6], k: u16 }
#[inline(never)] fn field(k: u16) -> S { S { t: [1, 2, 3, 4, 5, 6], k } }
#[inline(never)] fn over(r: &mut [u32; 5], i: usize) -> u32 { let old = r[i]; *r = [9, 8, 7, 6, 5]; old * 10 + r[i] }
#[inline(never)] fn options(i: usize) -> u32 { let t = [Some(1u32), None, Some(3), Some(4), None]; t[i].unwrap_or(9) }
#[inline(never)] fn out(i: usize) -> u32 { let t = [1u32, 2, 3, 4]; t[i] }
fn main() {
    p(read(id(2))); p(write(id(1))); p(twice(id(2))); p(each()); p((floats(id(1)) + 100) as u32); p(floats(id(4)) as u32); p(structs(id(0))); p(structs(id(1))); p(nested(id(1), id(2))); p(nested(id(2), id(0)));
    p(strs(id(0))); p(strs(id(3))); for i in 0..5 { p((small(id(i)) + 200) as u32); } p(gives(id(0))[id(0)] + gives(id(7))[id(0)]); p(depth(4, core::ptr::null()) as u32); p(apart() as u32);
    let (a, b) = gen((1u8, 300u16), id(3)); p(a.1 as u32 + b); let (a, b) = gen(2.5f64, id(1)); p((a * 2.0) as u32 + b); p(clos(id(1))); p(effects()); let s = field(id(9)); p(s.t[id(5)] as u32 * 10 + s.k as u32);
    let mut r = [1, 2, 3, 4, 5]; p(over(&mut r, id(1))); p(r[id(4)]); p(options(id(0)) * 100 + options(id(1)) * 10 + options(id(2))); out(id(4));
}
