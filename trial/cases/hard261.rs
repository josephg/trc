use lab::*; trait Src { type It: Iterator<Item = u8>; fn it(self) -> Self::It; }
struct R(u8); impl Src for R { type It = Range<u8>; fn it(self) -> Range<u8> { 0..self.0 } }
fn total<S: Src>(s: S) -> u32 { let mut n = 0; for x in s.it() { n += x as u32 } n }
fn firsts<I>(i: I) -> Vec<I::Item> where I: Iterator, I::Item: Clone { let mut v = Vec::new(); for x in i { v.push(x.clone()); v.push(x) } v }
fn main() { show!(total(R(5))); show!(firsts(R(2).it().map(|x| x + 1))); }
