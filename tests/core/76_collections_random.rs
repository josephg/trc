// Random operations on maps, queues, heaps and lists; the output is a hash of all that is seen.
use std::collections::{BTreeMap, BTreeSet, BinaryHeap, LinkedList, VecDeque}; use std::ops::Bound::*; use std::rc::Rc; use std::cell::Cell;
struct R(u64); impl R { fn n(&mut self, m: u64) -> u64 { self.0 ^= self.0 << 13; self.0 ^= self.0 >> 7; self.0 ^= self.0 << 17; (self.0 >> 3) % m } }
struct H(u64); impl H { fn a(&mut self, x: u64) { self.0 = (self.0 ^ x).wrapping_mul(0x100000001b3).rotate_left(5); } }
#[derive(Clone)] struct T(u32, Rc<Cell<i64>>); impl T { fn new(x: u32, c: &Rc<Cell<i64>>) -> T { c.set(c.get() + 1); T(x, c.clone()) } } impl Drop for T { fn drop(&mut self) { self.1.set(self.1.get() * 3 % 1000003 + self.0 as i64); } }
fn main() {
    let c = Rc::new(Cell::new(0i64)); let mut h = H(7);
    for seed in 1..40u64 {
        let mut r = R(seed.wrapping_mul(0x9E3779B97F4A7C15)); let size = [8, 40, 300, 3000][seed as usize % 4];
        let mut m: BTreeMap<u32, T> = BTreeMap::new(); let mut s: BTreeSet<String> = BTreeSet::new(); let mut q: VecDeque<T> = VecDeque::new(); let mut b = BinaryHeap::new(); let mut l: LinkedList<u64> = LinkedList::new();
        for i in 0..size * 4 {
            let k = r.n(size) as u32;
            match r.n(16) {
                0..=5 => { let o = m.insert(k, T::new(i as u32, &c)); h.a(o.map_or(0, |t| t.0 as u64 + 1)); s.insert(format!("k{k}")); }
                6..=8 => { h.a(m.remove(&k).map_or(9, |t| t.0 as u64)); h.a(s.remove(&format!("k{k}")) as u64); }
                9 => { let (lo, hi) = (k.min(size as u32 / 2), k.max(size as u32 / 2)); for (a, b) in m.range((Excluded(lo), Included(hi))).rev().take(5) { h.a(*a as u64 * 31 + b.0 as u64); } for (_, v) in m.range_mut(lo..=hi).take(3) { v.0 += 1; } }
                10 => { q.push_back(T::new(k, &c)); q.push_front(T::new(k + 1, &c)); if q.len() > 20 { let n = r.n(q.len() as u64) as usize; q.rotate_left(n); drop(q.drain(n / 2..n)); } h.a(q.iter().map(|t| t.0 as u64).sum()); }
                11 => { if let Some(t) = q.pop_front() { h.a(t.0 as u64); } if !q.is_empty() { let n = r.n(q.len() as u64) as usize; q.remove(n); q.swap_remove_back(n); if n <= q.len() { q.insert(n, T::new(5, &c)); } } }
                12 => { b.push((k, i)); if b.len() > 9 { h.a(b.pop().unwrap().0 as u64); *b.peek_mut().unwrap() = (3, 3); } h.a(b.peek().unwrap().1); }
                13 => { l.push_back(k as u64); l.push_front(i); if l.len() > 7 { let mut t = l.split_off(3); t.append(&mut l); l = t; l.pop_back(); } h.a(l.iter().fold(0, |a: u64, x| a.wrapping_mul(3) ^ x)); }
                14 => { let mut e = m.entry(k).or_insert_with(|| T::new(77, &c)); e.0 ^= 1; let x = T::new(1, &c); e = m.entry(k + 1).and_modify(|t| t.0 += 2).or_insert(x); h.a(e.0 as u64); }
                _ => { if let Some((k, v)) = m.pop_first() { h.a(k as u64 + v.0 as u64); } h.a(m.last_key_value().map_or(0, |x| *x.0 as u64)); if r.n(9) == 0 { let mut t = m.split_off(&k); h.a(t.len() as u64); if r.n(2) == 0 { m.append(&mut t); } else { m.retain(|k, _| k % 3 != 0); } } }
            }
            h.a(m.len() as u64 * 5 + s.len() as u64); h.a(c.get() as u64);
        }
        for (k, v) in m { h.a(k as u64 * 7 + v.0 as u64); } for x in s.iter().step_by(3) { h.a(x.len() as u64 + x.as_bytes()[x.len() - 1] as u64); } println!("{seed} {:x} {} {:?}", h.0, c.get(), b.into_sorted_vec().first());
    }
}
