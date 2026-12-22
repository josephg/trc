//! A field in two dimensions: the game of life with wrapped edges, and shortest ways through a maze.
extern "C" { fn putchar(c: i32) -> i32; fn malloc(n: usize) -> *mut u8; }
static mut SIZE: usize = 320;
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

struct Grid<T: 'static> { w: usize, h: usize, d: &'static mut [T] }
impl<T: Copy> Grid<T> {
    fn new(w: usize, h: usize, v: T) -> Grid<T> { Grid { w, h, d: slice(w * h, v) } }
    fn get(&self, x: usize, y: usize) -> T { self.d[y * self.w + x] }
    fn set(&mut self, x: usize, y: usize, v: T) { let w = self.w; self.d[y * w + x] = v; }
}
fn life(a: &Grid<u8>, b: &mut Grid<u8>) {
    for y in 0..a.h {
        for x in 0..a.w {
            let mut n = 0;
            for (dx, dy) in [(0, 0), (1, 0), (2, 0), (0, 1), (2, 1), (0, 2), (1, 2), (2, 2)] {
                n += a.get((x + a.w + dx - 1) % a.w, (y + a.h + dy - 1) % a.h);
            }
            b.set(x, y, (n == 3 || n == 2 && a.get(x, y) == 1) as u8);
        }
    }
}
fn ways(wall: &Grid<u8>, dist: &mut Grid<u32>, queue: &mut [(u16, u16)]) -> u64 {
    for d in dist.d.iter_mut() { *d = u32::MAX; }
    let (mut head, mut tail, mut sum) = (0, 1, 0u64);
    queue[0] = (0, 0); dist.set(0, 0, 0);
    while head < tail {
        let (x, y) = (queue[head].0 as usize, queue[head].1 as usize);
        head += 1;
        let d = dist.get(x, y);
        sum += d as u64;
        let mut go = |x: usize, y: usize| if wall.get(x, y) == 0 && dist.get(x, y) == u32::MAX { dist.set(x, y, d + 1); queue[tail] = (x as u16, y as u16); tail += 1; };
        if x > 0 { go(x - 1, y); }
        if y > 0 { go(x, y - 1); }
        if x + 1 < wall.w { go(x + 1, y); }
        if y + 1 < wall.h { go(x, y + 1); }
    }
    sum
}
fn main() {
    let n = size();
    let mut r = Rng { s: 2024 };
    let (mut a, mut b) = (Grid::new(n, n, 0u8), Grid::new(n, n, 0u8));
    for y in 0..n { for x in 0..n { a.set(x, y, (r.next() % 3 == 0) as u8); } }
    for _ in 0..40 { life(&a, &mut b); life(&b, &mut a); }
    let mut sum = 0u64;
    for x in a.d.iter() { sum = sum * 3 % 1000000007 + *x as u64; }
    let mut dist = Grid::new(n, n, 0u32);
    let queue = slice(n * n, (0u16, 0u16));
    for k in 0..60 { for y in 0..n { for x in 0..n { b.set(x, y, (r.next() % 4 == 0 && x + y > 2) as u8); } } sum += ways(&b, &mut dist, queue) * k; }
    show(sum);
}
