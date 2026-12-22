// Floats in `extern "C"` signatures: vector registers, their stack arguments, structs of floats; from both sides, by name and by pointer.
extern "C" { fn putchar(c: i32) -> i32; }
fn hex(v: u64) { let mut i = 60; loop { let d = (v >> i) as u32 & 15; unsafe { putchar(if d < 10 { 48 + d as i32 } else { 87 + d as i32 }); } if i == 0 { break; } i -= 4; } unsafe { putchar(32); } }
fn d(x: f64) { hex(unsafe { *(&x as *const f64 as *const u64) }) }
fn nl() { unsafe { putchar(10); } }
#[repr(C)] #[derive(Clone, Copy)] struct V2 { x: f32, y: f32 }
#[repr(C)] #[derive(Clone, Copy)] struct V3 { x: f32, y: f32, z: f32 }
#[repr(C)] #[derive(Clone, Copy)] struct V4 { a: [f64; 4] }
#[repr(C)] #[derive(Clone, Copy)] struct Mix { a: f64, n: i32, b: f32 }
#[repr(C)] #[derive(Clone, Copy)] struct One { v: V2, w: f32, k: u8 }
extern "C" fn swap(a: f64, b: f64, c: f64, e: f64) -> f64 { a + b * 10.0 + c * 100.0 + e * 1000.0 }
extern "C" fn many(a: f32, i: i32, b: f64, v: V2, c: f32, w: V3, e: f64, f: f32, n: i64, g: f64, h: f32) -> f64 { d(a as f64); d(b); d(v.x as f64); d(v.y as f64); d(c as f64); d(w.x as f64); d(w.y as f64); d(w.z as f64); d(e); d(f as f64); d(g); d(h as f64); hex(i as u64); hex(n as u64); nl(); a as f64 + b + e }
extern "C" fn v2(a: V2, b: V2) -> V2 { V2 { x: a.x + b.x, y: a.y * b.y } }
extern "C" fn v3(a: V3, k: f32) -> V3 { V3 { x: a.x * k, y: a.y * k, z: a.z * k } }
extern "C" fn v4(a: V4, b: V4, c: V4) -> V4 { V4 { a: [a.a[0] + b.a[1], b.a[2], c.a[3], a.a[3] - c.a[0]] } }
extern "C" fn mix(a: Mix, b: Mix, x: f32) -> Mix { Mix { a: a.a + b.a, n: a.n - b.n, b: x + b.b } }
extern "C" fn one(a: One, x: f64) -> One { One { v: V2 { x: a.w, y: x as f32 }, w: a.v.x, k: a.k + 1 } }
extern "C" fn gen<T>(x: T, y: f64, t: T) -> T { if y > 1.0 { x } else { t } }
extern "C" fn small(x: f32) -> f32 { -x }
fn call<T: Copy>(f: extern "C" fn(T, f64, T) -> T, x: T, y: T, k: f64) -> T { f(x, k, y) }
fn main() {
    let (a, b, c, e) = (1.5, 2.5, 3.25, 4.0);
    // The arguments are in the registers of each other.
    let (p, q, r, s) = (a * 2.0, b * 2.0, c * 2.0, e * 2.0);
    d(swap(s, r, q, p)); d(swap(q, p, s, r)); d(swap(a + b, a - b, a * b, a / b)); d(swap(p, p, p, 7.0)); d(swap(1.0, swap(a, b, c, e), 0.1, swap(e, e, b, a)));
    let f = swap; let g: extern "C" fn(f64, f64, f64, f64) -> f64 = swap; d(f(s, r, q, p)); d(g(b, a, e, c)); nl();
    d(many(1.5, -2, 0.1, V2 { x: 2.0, y: -3.0 }, 0.1, V3 { x: 4.0, y: 5.0, z: 6.0 }, 1e300, 7.5, -9, 1e-300, 8.5)); nl();
    let t = v2(V2 { x: 1.0, y: 2.0 }, V2 { x: 0.5, y: 0.25 }); d(t.x as f64); d(t.y as f64);
    let t = v3(V3 { x: 1.0, y: 2.0, z: 3.0 }, 0.3); d(t.x as f64); d(t.y as f64); d(t.z as f64);
    let t = v4(V4 { a: [1.0, 2.0, 3.0, 4.0] }, V4 { a: [5.0, 6.0, 7.0, 8.0] }, V4 { a: [9.0, 10.0, 11.0, 12.0] }); d(t.a[0]); d(t.a[1]); d(t.a[2]); d(t.a[3]); nl();
    let m = Mix { a: 1.25, n: 7, b: -0.5 }; let t = mix(m, Mix { a: 0.1, n: 9, b: 2.0 }, 4.0); d(t.a); hex(t.n as u64); d(t.b as f64);
    let o = One { v: V2 { x: 1.0, y: 2.0 }, w: 3.0, k: 254 }; let t = one(o, 0.7); d(t.v.x as f64); d(t.v.y as f64); d(t.w as f64); hex(t.k as u64); nl();
    d(call(gen::<f64>, 1.5, 2.5, 3.0)); d(call(gen::<f32>, 1.5, 2.5, 0.0) as f64); hex(call(gen::<i16>, -5, 6, 2.0) as u64); let t = call(gen::<V3>, V3 { x: 1.0, y: 2.0, z: 3.0 }, V3 { x: 4.0, y: 5.0, z: 6.0 }, 0.5); d(t.z as f64); let t = call(gen::<Mix>, m, m, 0.5); d(t.b as f64);
    small(1.0); d(small(small(2.5)) as f64 + small(p as f32) as f64); nl();
}
