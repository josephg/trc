// Pointers that are made for a call and used only while it runs.
use std::ops::Index;
#[derive(Clone)]
struct V { n: u32, m: u32, l: Vec<u32> }
impl Index<usize> for V { type Output = u32; fn index(&self, i: usize) -> &u32 { &self.l[i] } }
impl V {
    fn set(&mut self, n: u32) -> u32 { self.n = n; self.n }
    fn get(&self) -> u32 { self.n }
    fn own(&self) -> &u32 { &self.m }
    fn twice(&mut self) { self.set(self.n * 2); self.set(self.get() + self.m); }
    fn moved(&mut self, v: V) { self.n += v.n; }
    fn made(n: u32) -> V { V { n, m: n + 1, l: vec![n; 3] } }
}
fn add(a: &mut V, n: u32) { a.n += n; }
fn sum(a: &V, b: &V, n: u32) -> u32 { a.n + b.n + n }
fn at(a: &V, n: u32, m: u32) -> u32 { a.n + n * 10 + m * 100 }
fn main() {
    let mut v = V::made(4);
    let q = &v;
    v.set(q.n + 1);
    v.set(v.n + v.get());
    v.twice();
    let n = v.get();
    add(&mut v, n);
    assert_eq!((v.n, sum(&v, &v, v.n)), (50, 150));
    let w = v.clone();
    v.moved(w);
    assert_eq!((at(&v, v[1], v[(v.get() - v.get()) as usize]), V::made(7).own()), (540, &8));
    assert_eq!((V::made(8)).own() + V::made(9).set(3), 12);
    let mut other = V::made(1);
    let mut p = &mut other;
    for i in 0..3 { add(p, i); add(&mut v, p.n); if i == 1 { p = &mut v; break; } }
    add(p, 1);
    let last = p.n;
    assert_eq!((last, v.set(v.n)), (104, 104));
}
