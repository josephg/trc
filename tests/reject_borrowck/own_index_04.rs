// E0502
#![allow(warnings)]
#[derive(Clone, Copy)] struct N(i32);
impl std::ops::AddAssign for N { fn add_assign(&mut self, o: N) { self.0 += o.0 } }
fn d(v: &mut Vec<[usize; 4]>) { v[0].swap(v.len(), 1); } //~ ERROR
fn e(v: &mut [N]) { v[0] += v[0]; }
fn f(v: &mut [Vec<usize>]) { v[0].push(v.len()); }
fn g(v: &mut Vec<usize>) { v[0] += v.len(); v[0] += v[1]; v.push(v.len()); }
fn main() {}
