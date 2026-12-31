// A loan that is made at the beginning of a block, in a loop, and values that become raw pointers.
#![allow(warnings)]
mod push {
    pub struct P { h: f32, g: Vec<u32> } impl P { fn new(i: u32) -> P { P { h: 0.0, g: vec![] } } }
    fn push(v: &mut Vec<P>, p: P) -> &mut P { v.push(p); v.last_mut().unwrap() }
    fn lay(p: &mut P) {}
    pub fn a(out: &mut Vec<P>, segs: &[u32]) {
        let mut p = out.last_mut().unwrap();
        for (i, s) in segs.iter().enumerate() {
            if 0 < i { p = push(out, P::new(1)); p.h = 1.0; }
            if *s == 0 { continue; }
            lay(p);
        }
    }
    pub fn b(out: &mut Vec<P>, segs: &[u32]) {
        let mut p = out.last_mut().unwrap();
        for (i, s) in segs.iter().enumerate() {
            if 0 < i { p = out.push_mut(P::new(1)); p.h = 1.0; }
            for r in 0..*s { lay(p); }
        }
    }
    pub fn c(out: &mut Vec<P>, segs: &[u32]) {
        let mut p = out.last_mut().unwrap();
        for (i, s) in segs.iter().enumerate() {
            if 0 < i { p = push(out, P::new(1)); }
            p.g.push(1);
        }
    }
    pub struct In<'w> { w: &'w mut u32, n: u32 } impl<'w> In<'w> { fn new(w: &'w mut u32, n: u32) -> Self { In { w, n } } fn e(&self) -> u32 { 1 } fn ins(&mut self) {} }
    pub struct Ca<'w> { i: In<'w>, a: u32 }
    pub fn d(w: &mut u32, it: Vec<u32>) {
        let mut c = Ca { i: In::new(w, 1), a: 1 };
        for x in it { match c.i.e() { 1 => { if x != c.a { c = Ca { i: In::new(w, x), a: x } } c.i.ins(); } _ => panic!() } }
    }
    pub fn d2(w: &mut u32, it: Vec<u32>) {
        let mut c = Ca { i: In::new(w, 1), a: 1 };
        for x in it { if x != c.a { c = Ca { i: In::new(w, x), a: x } } c.i.ins(); }
    }
    pub fn d3(w: &mut u32, it: Vec<u32>) {
        let mut c = In::new(w, 1);
        for x in it { if x != c.n { c = In::new(w, x) } c.ins(); }
    }
    pub fn d4(w: &mut u32, it: Vec<u32>) {
        let mut c = Ca { i: unsafe { In::new(w, 1) }, a: 1 };
        c.i.ins();
        for x in it { if x != c.a { c = Ca { i: unsafe { In::new(w, x) }, a: x } } unsafe { c.i.ins() }; }
    }
}
mod push2 {
    pub fn e1(w: &mut u32, n: u32) { let mut c = &mut *w; while n > *c { c = &mut *w; } }
    fn new(w: &mut u32) -> &mut u32 { w }
    pub fn e2(w: &mut u32, n: u32) { let mut c = new(w); while n > *c { c = new(w); } }
    pub fn e3(w: &mut u32, n: u32) { let mut c = new(w); while n > *c { c = &mut *w; } }
    pub fn e4(w: &mut u32, n: u32) { let mut c = new(w); if n > *c { c = new(w); } *c = 1; }
    pub fn e5(w: &mut u32, n: u32) { let mut c = new(w); *c = 1; c = new(w); *c = 1; }
    pub fn e6(w: &mut u32, n: u32) { let mut c; loop { c = new(w); *c = 1; } }
    pub fn e7(w: &mut u32, n: u32) { let mut c = new(w); loop { c = new(w); *c = 1; } }
}
mod raw {
    use std::marker::PhantomData; pub struct F { s: Box<[u32]>, pub cols: usize } impl std::ops::Index<usize> for F { type Output = [u32]; fn index(&self, i: usize) -> &[u32] { &self.s[i..] } } impl std::ops::IndexMut<usize> for F { fn index_mut(&mut self, i: usize) -> &mut [u32] { &mut self.s[i..] } }
    pub struct V<'a> { data: *mut u32, stride: usize, p: PhantomData<&'a mut u32> } impl<'a> V<'a> { pub fn new(m: &'a mut F, x: usize) -> Self { Self { data: &mut m[x][x], stride: m.cols, p: PhantomData } } }
}
mod raw1 {
    pub struct F { s: Box<[u32]>, pub cols: usize }
    impl F { fn i(&mut self) -> &mut u32 { loop {} } }
    pub struct V { d: *mut u32, s: usize }
    pub fn a(m: &mut F) -> V { V { d: &mut *m.i(), s: m.cols } }
}
mod raw2 {
    pub struct F { s: Box<[u32]>, pub cols: usize }
    impl std::ops::Index<usize> for F { type Output = [u32]; fn index(&self, i: usize) -> &[u32] { &self.s[i..] } }
    impl std::ops::IndexMut<usize> for F { fn index_mut(&mut self, i: usize) -> &mut [u32] { &mut self.s[i..] } }
    pub struct V { d: *mut u32, s: usize } pub struct W { d: *mut [u32], s: usize }
    pub fn a(m: &mut F, x: usize) -> V { V { d: &mut m[x][x], s: m.cols } }
    pub fn b(m: &mut F, x: usize) -> W { W { d: &mut m[x], s: m.cols } }
    pub fn c(m: &mut F, x: usize) -> usize { let d: *mut u32 = &mut m[x][x]; m.cols }
    pub fn d(m: &mut F, x: usize) -> (*mut u32, usize) { (&mut m[x][x], m.cols) }
    pub fn e(m: &mut F, x: usize) -> (*mut u32, usize) { (&mut m[x][x] as *mut u32, m.cols) }
    pub fn f(m: &mut F, x: usize) -> V { V { d: &mut m.s[x], s: m.cols } }
    pub fn g(mut m: F, x: usize) -> V { V { d: &mut m[x][x], s: m.cols } }
}
mod heads {
    use std::sync::{Arc, Mutex}; pub struct W(std::cell::RefCell<Vec<u32>>); pub struct Q<'w>(std::cell::Ref<'w, Vec<u32>>); impl W { fn q(&self) -> Q<'_> { Q(self.0.borrow()) } } impl Drop for Q<'_> { fn drop(&mut self) {} } impl Q<'_> { fn iter(&mut self) -> std::slice::Iter<'_, u32> { self.0.iter() } }
    pub fn a() { let world = W(Default::default()); for _ in world.q().iter() { for _ in world.q().iter() {} } } pub fn b() { let t = Arc::new(Mutex::new(vec![1])); for e in t.lock().unwrap().iter() { println!("{e}"); } }
}
fn main() {}
