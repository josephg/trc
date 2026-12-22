//! A generic hash table with open addressing: insert, look up, remove.
extern "C" { fn putchar(c: i32) -> i32; fn malloc(n: usize) -> *mut u8; }
static mut SIZE: usize = 1200000;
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

trait Key: Copy + PartialEq { fn hash(&self) -> u64; }
impl Key for u64 { fn hash(&self) -> u64 { let x = (*self ^ (*self >> 32)).wrapping_mul(0x9E3779B97F4A7C15); x ^ (x >> 29) } }
#[derive(Clone, Copy, PartialEq)]
struct Point { x: i32, y: i32 }
impl Key for Point { fn hash(&self) -> u64 { ((self.x as u32 as u64) << 32 | self.y as u32 as u64).hash() } }
#[derive(Clone, Copy)]
enum Slot<K, V> { Empty, Gone, Full(K, V) }
struct Map<K: 'static, V: 'static> { slots: &'static mut [Slot<K, V>], mask: usize, len: usize }
impl<K: Key, V: Copy> Map<K, V> {
    fn new(bits: u32) -> Map<K, V> { Map { slots: slice(1 << bits, Slot::Empty), mask: (1 << bits) - 1, len: 0 } }
    fn find(&self, k: &K) -> Option<usize> {
        let mut i = k.hash() as usize & self.mask;
        loop {
            match &self.slots[i] {
                Slot::Empty => return None,
                Slot::Full(q, _) if *q == *k => return Some(i),
                _ => i = (i + 1) & self.mask,
            }
        }
    }
    fn get(&self, k: &K) -> Option<&V> { match self.find(k) { Some(i) => match &self.slots[i] { Slot::Full(_, v) => Some(v), _ => None }, None => None } }
    fn insert(&mut self, k: K, v: V) {
        if let Some(i) = self.find(&k) { self.slots[i] = Slot::Full(k, v); return; }
        let mut i = k.hash() as usize & self.mask;
        while let Slot::Full(..) = self.slots[i] { i = (i + 1) & self.mask; }
        self.slots[i] = Slot::Full(k, v);
        self.len += 1;
    }
    fn remove(&mut self, k: &K) -> bool { match self.find(k) { Some(i) => { self.slots[i] = Slot::Gone; self.len -= 1; true } None => false } }
}
fn main() {
    let n = size();
    let mut r = Rng { s: 1234567 };
    let mut a: Map<u64, u32> = Map::new(21);
    let mut b: Map<Point, u64> = Map::new(12);
    let mut sum = 0u64;
    for i in 0..n { let k = r.next() % (n as u64); let v = match a.get(&k) { Some(v) => *v + 1, None => i as u32 }; a.insert(k, v); }
    for _ in 0..3 * n { let k = r.next() % (2 * n as u64); if let Some(v) = a.get(&k) { sum += *v as u64; } }
    for k in 0..n as u64 / 2 { if a.remove(&k) { sum += 1; } }
    for i in 0..10 * n { let p = Point { x: (i % 53) as i32, y: (i % 47) as i32 }; match b.get(&p) { Some(v) => sum += *v, None => b.insert(p, i as u64) } }
    show(sum); show(a.len as u64); show(b.len as u64);
}
