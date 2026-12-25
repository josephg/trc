#![allow(warnings)]
pub fn eat<T>(t: T) {}
fn b(v: &[u8]) { let c = |n: String| move || v.iter().map(|x| *x as usize + n.len()).count(); }
fn d(v: Vec<String>) { let c = || || v.len(); eat(c()()); }
fn f(v: &[u8]) -> Vec<u8> { v.iter().flat_map(|a| v.iter().map(move |b| a + b)).collect() }
fn g(v: &[u8], w: &[u8]) -> Vec<u8> { let k = 3; v.iter().flat_map(|a| w.iter().filter(|b| **b > k).map(move |b| a + b)).collect() }
fn h(v: &[Vec<u8>]) -> usize { v.iter().flat_map(|a| a.iter().filter(|x| **x > 1)).count() }
fn j(v: &[Vec<u8>]) -> Vec<Option<u8>> { v.iter().map(|a| { let n = a.len(); a.iter().find(|x| **x as usize > n).copied() }).collect() }
fn m(v: &[u8]) { let mut t = 0; v.iter().for_each(|a| { v.iter().for_each(|b| t += a + b) }); let mut f = |n: u8| { let mut g = |m: u8| t += n + m; g(1) }; f(2); }
fn n<'a>(v: &'a [u8]) -> Box<dyn Fn(u8) -> Box<dyn Fn(u8) -> u8 + 'a> + 'a> { Box::new(move |a| Box::new(move |b| v[0] + a + b)) }
fn main() {}
