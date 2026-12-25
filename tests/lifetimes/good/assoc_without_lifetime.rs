trait Tr { type Out; fn get(self) -> Self::Out; }
impl<'a> Tr for &'a String { type Out = usize; fn get(self) -> usize { self.len() } }
fn call<T: Tr>(t: T) -> T::Out { t.get() }
struct Wr<I>(I);
impl<'a, I: Iterator<Item = &'a u8>> Iterator for Wr<I> { type Item = u8; fn next(&mut self) -> Option<u8> { self.0.next().map(|x| *x) } }
fn main() { let mut s = String::from("a"); let r = call(&s); s.push('b'); println!("{} {}", r, s);
 let mut v = vec![7]; let x = Wr(v.iter()).next(); v.clear(); println!("{:?}", x); }
