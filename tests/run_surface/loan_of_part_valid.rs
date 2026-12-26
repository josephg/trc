use std::io::IoSlice;
struct A<'a, const N: usize> { f: [&'a mut [u8]; N] } impl<'a, const N: usize> A<'a, N> { fn x(&mut self, i: usize) { for b in self.f[i..].iter_mut() { b[0] = 1; } } }
fn f<'a>(d: &mut [IoSlice<'a>], n: usize) -> usize { let a = d[..n].iter().map(|s| s.len()).sum::<usize>(); a + g(&mut d[n..]) } fn g(d: &mut [IoSlice<'_>]) -> usize { d.len() }
fn h(t: &'static [(&'static str, &'static [(char, char)])], i: usize) -> &'static [(char, char)] { t[i..].iter().next().unwrap().1 }
fn main() {}
