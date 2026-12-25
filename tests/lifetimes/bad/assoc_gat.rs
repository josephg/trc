trait Lend { type Item<'a> where Self: 'a; fn next<'a>(&'a mut self) -> Self::Item<'a>; }
struct W(Vec<u8>); impl Lend for W { type Item<'a> = &'a mut [u8]; fn next<'a>(&'a mut self) -> &'a mut [u8] { &mut self.0 } }
fn main() { let mut w = W(vec![1]); let a = w.next();
 let b = w.next();
 a[0] = 1; b[0] = 2; }
