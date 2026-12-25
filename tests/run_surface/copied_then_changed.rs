// What is copied from behind a pointer does not need that any more: the place may change before the copy is used.
#![allow(warnings)]
#[derive(Clone, Copy)] pub enum Opt<T> { None, Some(T) }
impl<T: Copy> Opt<T> { fn unwrap_or(self, o: T) -> T { match self { Opt::Some(x) => x, _ => o } } fn is_none(&self) -> bool { false } }
#[derive(Clone, Copy)] enum Id { A, B }
#[derive(Clone, Copy)] struct T { line: Opt<usize>, id: Id, n: u32 }
impl T {
    fn num(&mut self) -> &Opt<usize> { &self.line }
    fn root(&mut self, _: T) -> &mut Id { &mut self.id }
    fn info(&self, _: bool) -> Opt<bool> { Opt::None }
    fn r1(&mut self) { let i = self.num(); self.line = *i; }
    fn r2(&mut self) { let i = self.root(*self); self.id = *i; }
    fn r3(&mut self) { match (self.n, self.n) { (a, b) => { let i = self.num(); match (a, a) { (0, 1) => self.line = *i, (_, _) => *self = *self, _ => {} } } _ => {} } }
}
enum P { C(Opt<bool>, Opt<bool>, u8), D }
impl P { fn info(&self, _: bool) -> Opt<bool> { Opt::None } }
fn r4() { let mut inst = P::D; if let P::C(Opt::Some(g), m, 11) = &mut inst { if m.unwrap_or(inst.info(true).is_none()) { return; } } }
fn r5() { let mut v = Some(1); let m = &mut v; let _ = m.unwrap_or(v.is_none() as i32); }
fn r6() { let mut v = (1, 2); let m = &mut v.0; let _ = (*m).max(v.0); let m = &mut v; let _ = m.0.max(v.0); let m = &mut v; let _ = m.0 + v.0; }
fn main() {}
fn r7() { let mut r = &1; let p = &mut r; r = *p; let p = &mut r; let q = (*p).max(r); }
fn r8() { let x = 5; let mut o = Some(&x); let p = &mut o; let q = p.or(o); drop(q); let p = &mut o; o = *p; drop(o); }
