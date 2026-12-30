// edition: 2024
// Loans and lifetimes that are right: two phases, reborrows, parts, loops, drops that need nothing, objects.
#![allow(warnings)]
use std::collections::HashMap;
pub struct D<'a>(&'a mut i32);
impl Drop for D<'_> { fn drop(&mut self) {} }
pub fn vec_of_refs() -> i32 { let mut v = vec![]; let x = 1; v.push(&x); *v[0] }
pub fn two_phase(v: &mut Vec<usize>) { v.push(v.len()); let n = &v; v.len(); }
pub fn nll(mut x: i32) -> i32 { let r = &mut x; *r += 1; x += 1; x }
pub fn fields(p: &mut (i32, i32)) { let (a, b) = (&mut p.0, &mut p.1); std::mem::swap(a, b) }
pub fn first<'a>(v: &'a [String]) -> &'a str { &v[0] }
pub fn longest<'a>(a: &'a str, b: &'a str) -> &'a str { if a.len() > b.len() { a } else { b } }
pub fn map<'a>(m: &'a mut HashMap<String, i32>, k: &str) -> &'a mut i32 { m.entry(k.to_string()).or_insert(0) }
pub fn closure(v: &mut Vec<i32>) { let mut add = |x| v.push(x); add(1); add(2); v.push(3); }
pub fn iter(v: &[i32]) -> impl Iterator<Item = i32> + '_ { v.iter().map(|x| x + 1) }
pub fn list(mut l: &mut Option<Box<N>>) -> &mut Option<Box<N>> { while let Some(n) = l { l = &mut n.next } l }
pub struct N { next: Option<Box<N>> }
pub fn guard(m: &std::cell::RefCell<Vec<i32>>) -> usize { let mut b = m.borrow_mut(); b.push(1); let n = b.len(); drop(b); n + m.borrow().len() }
pub fn split(s: &str) -> Vec<&str> { let mut v: Vec<&str> = s.split(' ').collect(); v.sort_by(|a, b| a.len().cmp(&b.len())); v }
pub fn text() -> &'static str { let s = "a"; s }
pub fn lent_to_drop() -> i32 { let mut x = 1; { let d = D(&mut x); } x = 2; x }
pub fn dynamic(x: &i32) -> Box<dyn Fn() -> i32 + '_> { Box::new(move || *x) }
pub struct S<'a> { of: &'a str, at: usize }
impl<'a> S<'a> { pub fn next(&mut self) -> Option<&'a str> { let r = &self.of[self.at..]; self.at += 1; Some(r) } pub fn new(of: &'a str) -> Self { S { of, at: 0 } } }
pub fn use_it(t: String) -> usize { let mut s = S::new(&t); let mut n = 0; while let Some(x) = s.next() { n += x.len(); if n > 3 { break } } n }
fn main() {
    println!("{} {}", vec_of_refs(), use_it("abcdef".into()))
}
