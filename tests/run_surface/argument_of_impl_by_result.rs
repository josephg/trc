// `B` of `impl<B, S, F: FnMut(&mut S) -> Option<B>>` is told by a fn pointer alone, whose result has a lifetime that nobody names.
use std::{iter, slice};
struct Rec(Vec<Vec<u8>>);
struct Sel(Vec<usize>);
type G = for<'c> fn(&mut &'c Rec, &usize) -> Option<&'c [u8]>;
impl Sel { fn sel<'a, 'b>(&'a self, row: &'b Rec) -> iter::Scan<slice::Iter<'a, usize>, &'b Rec, G> {
  fn get<'c>(row: &mut &'c Rec, i: &usize) -> Option<&'c [u8]> { Some(&row.0[*i]) }
  let get: G = get; self.0.iter().scan(row, get) } }
fn main() { by_bounds(); let r = Rec(vec![b"a".to_vec(), b"bcd".to_vec()]); let s = Sel(vec![1, 0]);
  println!("{}", s.sel(&r).any(|f| f.len() == 3)); println!("{:?}", s.sel(&r).collect::<Vec<_>>()); for x in s.sel(&r) { println!("{}", x.len()); } }
struct Sc<S, F>(S, F); trait It { type I; fn nx(&mut self) -> Option<Self::I>; }
impl<B, S, F: FnMut(&mut S, &u8) -> Option<B>> It for Sc<S, F> { type I = B; fn nx(&mut self) -> Option<B> { let b = (self.1)(&mut self.0, &1); println!("{}", std::mem::size_of::<B>()); b } }
type G2 = for<'c> fn(&mut &'c [u8], &u8) -> Option<&'c [u8]>;
fn g<'c>(r: &mut &'c [u8], n: &u8) -> Option<&'c [u8]> { Some(&r[*n as usize..]) }
fn by_bounds() { let v = [1, 2, 3]; println!("{:?}", Sc(&v[..], g as G2).nx()); println!("{:?}", Sc(&v[..], g).nx()); println!("{:?}", Sc(1u8, |s: &mut u8, n: &u8| Some(*s + *n)).nx()); }
