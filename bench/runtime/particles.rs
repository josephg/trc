//! A step of a game: particles in an array of structs, a vector type with operators, forces, walls, a grid for collisions.
extern "C" { fn putchar(c: i32) -> i32; fn malloc(n: usize) -> *mut u8; }
static mut SIZE: usize = 6000;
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
use core::ops::{Add, AddAssign, Mul, Sub};

#[derive(Clone, Copy, PartialEq)]
struct Vec2 { x: f32, y: f32 }
impl Vec2 {
    fn new(x: f32, y: f32) -> Vec2 { Vec2 { x, y } }
    fn dot(self, o: Vec2) -> f32 { self.x * o.x + self.y * o.y }
    fn len2(self) -> f32 { self.dot(self) }
}
impl Add for Vec2 { type Output = Vec2; fn add(self, o: Vec2) -> Vec2 { Vec2::new(self.x + o.x, self.y + o.y) } }
impl Sub for Vec2 { type Output = Vec2; fn sub(self, o: Vec2) -> Vec2 { Vec2::new(self.x - o.x, self.y - o.y) } }
impl Mul<f32> for Vec2 { type Output = Vec2; fn mul(self, k: f32) -> Vec2 { Vec2::new(self.x * k, self.y * k) } }
impl AddAssign for Vec2 { fn add_assign(&mut self, o: Vec2) { *self = *self + o; } }
#[derive(Clone, Copy)]
struct Particle { pos: Vec2, vel: Vec2, mass: f32, life: i32, next: u32 }
const SIDE: usize = 64;
const NONE: u32 = u32::MAX;
struct World { ps: &'static mut [Particle], grid: &'static mut [u32], hits: u64, born: u64, rng: Rng }
impl World {
    fn spawn(rng: &mut Rng) -> Particle {
        let pos = Vec2::new(rng.float() as f32, rng.float() as f32) * SIDE as f32;
        let vel = Vec2::new(rng.float() as f32 - 0.5, rng.float() as f32 - 0.5) * 20.0;
        Particle { pos, vel, mass: 1.0 + rng.float() as f32, life: 50 + (rng.next() % 400) as i32, next: NONE }
    }
    fn cell(p: Vec2) -> usize { (p.y as usize).min(SIDE - 1) * SIDE + (p.x as usize).min(SIDE - 1) }
    fn advance(&mut self, dt: f32) {
        let gravity = Vec2::new(0.0, -9.8);
        let side = SIDE as f32;
        for p in self.ps.iter_mut() {
            p.life -= 1;
            if p.life <= 0 { *p = World::spawn(&mut self.rng); self.born += 1; }
            let drag = p.vel * -0.05;
            p.vel += (gravity + drag * (1.0 / p.mass)) * dt;
            p.pos += p.vel * dt;
            if p.pos.x < 0.0 { p.pos.x = 0.0; p.vel.x = -p.vel.x; }
            if p.pos.x > side { p.pos.x = side; p.vel.x = -p.vel.x; }
            if p.pos.y < 0.0 { p.pos.y = 0.0; p.vel.y = -p.vel.y * 0.9; }
            if p.pos.y > side { p.pos.y = side; p.vel.y = -p.vel.y; }
        }
    }
    fn collide(&mut self) {
        for c in self.grid.iter_mut() { *c = NONE; }
        for i in 0..self.ps.len() {
            let c = World::cell(self.ps[i].pos);
            let mut j = self.grid[c];
            while j != NONE {
                let (a, b) = (self.ps[i], self.ps[j as usize]);
                let d = a.pos - b.pos;
                let r = d.len2();
                if r < 0.04 && r > 0.0 {
                    let dv = a.vel - b.vel;
                    let k = 2.0 * dv.dot(d) / ((a.mass + b.mass) * r);
                    self.ps[i].vel = a.vel - d * (k * b.mass);
                    self.ps[j as usize].vel = b.vel + d * (k * a.mass);
                    self.hits += 1;
                }
                j = b.next;
            }
            self.ps[i].next = self.grid[c];
            self.grid[c] = i as u32;
        }
    }
}
fn main() {
    let n = size();
    let mut rng = Rng { s: 0x2545F4914F6CDD1D };
    let ps = slice(n, World::spawn(&mut rng));
    for p in ps.iter_mut() { *p = World::spawn(&mut rng); }
    let mut w = World { ps, grid: slice(SIDE * SIDE, NONE), hits: 0, born: 0, rng };
    for _ in 0..1500 { w.advance(1.0 / 60.0); w.collide(); }
    let mut e = Vec2::new(0.0, 0.0);
    for p in w.ps.iter() { e += p.vel; }
    show(w.hits); show(w.born); show(e.x.to_bits() as u64);  show(e.y.to_bits() as u64);
}
