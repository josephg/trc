struct Wr<I>(I);
impl<I: Iterator> Iterator for Wr<I> { type Item = (u8, I::Item); fn next(&mut self) -> Option<Self::Item> { self.0.next().map(|x| (0, x)) } }
fn main() { let mut v = vec![String::new()]; let x = Wr(Wr(v.iter())).next();
 v.clear();
 println!("{:?}", x); }
