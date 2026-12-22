//! Following pointers: a binary search tree, and lists through nodes in random order.
extern "C" { fn putchar(c: i32) -> i32; fn malloc(n: usize) -> *mut u8; }
static mut SIZE: usize = 900000;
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

struct Node { key: u32, sum: u64, left: *mut Node, right: *mut Node, next: *mut Node }
fn node(key: u32) -> *mut Node { unsafe { let p = malloc(core::mem::size_of::<Node>()) as *mut Node; p.write(Node { key, sum: 0, left: core::ptr::null_mut(), right: core::ptr::null_mut(), next: core::ptr::null_mut() }); p } }
struct Tree { root: *mut Node, len: usize }
impl Tree {
    fn insert(&mut self, key: u32) -> *mut Node {
        unsafe {
            let mut at = &raw mut self.root;
            while !(*at).is_null() { let n = *at; if (*n).key == key { return n; } at = if key < (*n).key { &raw mut (*n).left } else { &raw mut (*n).right }; }
            *at = node(key); self.len += 1; *at
        }
    }
    fn has(&self, key: u32) -> bool {
        let mut n = self.root;
        unsafe { while !n.is_null() { if (*n).key == key { return true; } n = if key < (*n).key { (*n).left } else { (*n).right }; } }
        false
    }
}
unsafe fn total(n: *mut Node) -> u64 { if n.is_null() { return 0; } let s = total((*n).left) + total((*n).right) + (*n).key as u64; (*n).sum = s; s }
fn main() {
    let n = size() / 10;
    let mut r = Rng { s: 31337 };
    let mut t = Tree { root: core::ptr::null_mut(), len: 0 };
    let mut head: *mut Node = core::ptr::null_mut();
    for _ in 0..n { let len = t.len; let p = t.insert((r.next() % 1000000) as u32); if t.len != len { unsafe { (*p).next = head; } head = p; } }
    let mut sum = 0u64;
    for _ in 0..20 * n { if t.has((r.next() % 1000000) as u32) { sum += 1; } }
    for i in 0..100 {
        let mut p = head;
        while !p.is_null() { unsafe { sum = sum.wrapping_add((*p).key as u64 ^ i); p = (*p).next; } }
        sum ^= unsafe { total(t.root) };
    }
    show(sum); show(t.len as u64);
}
