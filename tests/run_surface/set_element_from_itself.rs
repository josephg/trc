// The right side of an assignment is read before the place on its left, whose index is read again after it.
use std::collections::HashMap;
use std::ops::{Index, IndexMut};

struct Own(Vec<u32>);
impl Index<usize> for Own {
    type Output = u32;
    fn index(&self, i: usize) -> &u32 { &self.0[i] }
}
impl IndexMut<usize> for Own {
    fn index_mut(&mut self, i: usize) -> &mut u32 { &mut self.0[i] }
}
struct Holder { a: Vec<u32>, own: Own, m: HashMap<u32, u32>, at: usize }

impl Holder {
    fn n(&mut self) -> u32 { self.at += 1; self.a.len() as u32 }
    fn set(&mut self, i: usize) {
        self.a[i] = self.n();
        self.a[i] += self.a.len() as u32;
        self.a[self.at] = self.a[i] + self.n();
        self.own[i] = self.own[i + 1];
        self.own[i] += self.a[i];
        *self.m.get_mut(&1).unwrap() = self.m[&2] + self.m.len() as u32;
    }
}
fn all(a: &mut Vec<u32>, s: &mut [u32], i: usize) {
    a[i] = a.len() as u32;
    a[i + 1] = a[0];
    a[i] += a.len() as u32;
    a[s[0] as usize] = a[i] + a[s[0] as usize];
    s[i] = s.len() as u32;
    s[i] -= s[i - 1];
}
fn nested(v: &mut Vec<Vec<u32>>, i: usize) {
    v[i][i] = v.len() as u32;
    v[i][i] = v[i].len() as u32 + v[i][0];
    v[i] = v[0].clone();
    let n = v[i - 1][0] as usize;
    v[n].push(7);
}

fn main() {
    let (mut a, mut s) = (vec![0, 1, 2, 3], [1, 2, 3]);
    all(&mut a, &mut s, 1);
    println!("{a:?} {s:?}");
    let mut h = Holder { a: vec![1, 2, 3], own: Own(vec![4, 5]), m: HashMap::from([(1, 1), (2, 2)]), at: 0 };
    h.set(0);
    println!("{:?} {:?} {} {}", h.a, h.own.0, h.m[&1], h.at);
    let mut v = vec![vec![1, 2], vec![0, 5]];
    nested(&mut v, 1);
    println!("{v:?}");
}
