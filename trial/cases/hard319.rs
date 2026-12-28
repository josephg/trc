use lab::*; struct M<F> { f: F, n: u32 } impl<F> M<F> where F: FnMut(u32) -> u32 { fn step(&mut self) -> u32 { self.n = (self.f)(self.n); self.n } }
fn main() { let mut calls = 0; let mut m = M { f: |x| { calls += 1; x * 2 }, n: 1 }; m.step(); show!(m.step()); show!(calls); }
