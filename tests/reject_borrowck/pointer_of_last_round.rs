// E0503
// What a call uses only while it runs is still used until then.
#![allow(dead_code)]
struct V { n: u32, m: u32 }
impl V { fn set(&mut self, n: u32) { self.n = n; } fn part(&mut self, m: &u32) { self.n = *m; } fn get(&self) -> u32 { self.n } }
fn two(a: &mut V, b: &V) { a.n = b.n; }
fn both(a: &mut V, b: &mut V) { a.n = b.n; }
fn add(a: &mut V, n: u32) { a.n += n; }
fn gives(a: &V, b: V) -> u32 { a.n + b.n }
fn part_and(a: &u32, b: &mut V) -> u32 { b.n = *a; b.n }
fn see(a: &V, b: ()) -> u32 { let _ = b; a.n }
fn main() {
    let mut v = V { n: 1, m: 2 };
    let mut w = V { n: 5, m: 6 };
    let mut q = &mut w;
    for _ in 0..3 {
        add(q, v.n); //~ ERROR
        q = &mut v;
    }
}
