//! Draws spheres with rays: a vector of three f64 with operators, Option, small methods.
extern "C" { fn putchar(c: i32) -> i32; fn malloc(n: usize) -> *mut u8; }
static mut SIZE: usize = 800;
/// The size of the work, read so that no compiler knows it.
fn size() -> usize { unsafe { core::ptr::read_volatile(&raw const SIZE) } }
/// Memory that stays: `n` copies of `v`.
#[allow(dead_code)]
fn slice<T: Copy>(n: usize, v: T) -> &'static mut [T] {
    unsafe { let p = malloc(n * core::mem::size_of::<T>()) as *mut T; let mut i = 0; while i < n { p.add(i).write(v); i += 1; } core::slice::from_raw_parts_mut(p, n) }
}
fn show(n: u64) { if n > 9 { show(n / 10); } unsafe { putchar((b'0' + (n % 10) as u8) as i32); } }
/// A small random generator (xorshift).
#[allow(dead_code)]
struct Rng { s: u64 }
#[allow(dead_code)]
impl Rng {
    fn next(&mut self) -> u64 { self.s ^= self.s << 13; self.s ^= self.s >> 7; self.s ^= self.s << 17; self.s }
    fn float(&mut self) -> f64 { (self.next() >> 11) as f64 / 9007199254740992.0 }
}
use core::ops::{Add, Mul, Neg, Sub};

#[derive(Clone, Copy)]
struct V { x: f64, y: f64, z: f64 }
fn v(x: f64, y: f64, z: f64) -> V { V { x, y, z } }
impl Add for V { type Output = V; fn add(self, o: V) -> V { v(self.x + o.x, self.y + o.y, self.z + o.z) } }
impl Sub for V { type Output = V; fn sub(self, o: V) -> V { v(self.x - o.x, self.y - o.y, self.z - o.z) } }
impl Mul<f64> for V { type Output = V; fn mul(self, k: f64) -> V { v(self.x * k, self.y * k, self.z * k) } }
impl Neg for V { type Output = V; fn neg(self) -> V { v(-self.x, -self.y, -self.z) } }
impl V { fn dot(self, o: V) -> f64 { self.x * o.x + self.y * o.y + self.z * o.z } fn unit(self) -> V { self * (1.0 / self.dot(self).sqrt()) } }
#[derive(Clone, Copy)]
struct Ray { from: V, dir: V }
#[derive(Clone, Copy)]
struct Sphere { at: V, r: f64, color: V, mirror: f64 }
struct Hit<'a> { t: f64, s: &'a Sphere }
impl Sphere {
    fn meet(&self, ray: &Ray) -> Option<f64> {
        let d = self.at - ray.from;
        let b = d.dot(ray.dir);
        let q = b * b - d.dot(d) + self.r * self.r;
        if q < 0.0 { return None; }
        let s = q.sqrt();
        if b - s > 1e-4 { Some(b - s) } else if b + s > 1e-4 { Some(b + s) } else { None }
    }
}
fn first<'a>(w: &'a [Sphere], ray: &Ray) -> Option<Hit<'a>> {
    let mut best: Option<Hit<'a>> = None;
    for s in w { if let Some(t) = s.meet(ray) { let closer = match &best { None => true, Some(h) => t < h.t }; if closer { best = Some(Hit { t, s }); } } }
    best
}
fn color(w: &[Sphere], ray: &Ray, depth: u32) -> V {
    let light = v(-0.5, 0.8, -0.6).unit();
    match first(w, ray) {
        None => v(0.4, 0.6, 0.9) * (0.5 + 0.5 * ray.dir.y),
        Some(h) => {
            let p = ray.from + ray.dir * h.t;
            let n = (p - h.s.at).unit();
            let lit = if first(w, &Ray { from: p, dir: light }).is_some() { 0.1 } else { 0.1 + 0.9 * n.dot(light).max(0.0) };
            let own = h.s.color * lit;
            if depth == 0 || h.s.mirror == 0.0 { return own; }
            let back = ray.dir - n * (2.0 * ray.dir.dot(n));
            own * (1.0 - h.s.mirror) + color(w, &Ray { from: p, dir: back }, depth - 1) * h.s.mirror
        }
    }
}
fn main() {
    let n = size();
    let mut r = Rng { s: 777 };
    let w = slice(24, Sphere { at: v(0.0, -1000.0, 0.0), r: 999.0, color: v(0.7, 0.7, 0.7), mirror: 0.1 });
    for s in w.iter_mut().skip(1) { *s = Sphere { at: v(r.float() * 8.0 - 4.0, r.float() * 3.0 - 0.8, r.float() * 6.0 + 2.0), r: 0.2 + r.float() * 0.6, color: v(r.float(), r.float(), r.float()), mirror: if r.float() < 0.4 { 0.5 } else { 0.0 } }; }
    let mut h = 0u64;
    for y in 0..n { for x in 0..n {
        let dir = v((x as f64 / n as f64 - 0.5) * 1.6, (0.5 - y as f64 / n as f64) * 1.6, 1.0).unit();
        let c = color(w, &Ray { from: v(0.0, 0.5, -4.0), dir }, 4);
        h = h.wrapping_mul(1099511628211).wrapping_add((c.x * 255.0) as u64 ^ ((c.y * 255.0) as u64) << 8 ^ ((c.z * 255.0) as u64) << 16);
    } }
    show(h);
}
