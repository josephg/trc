// `?Sized` in the `where` of an impl without a trait.
struct R<W: ?Sized>(i32, Box<W>); trait Clo { fn c(&self) -> usize; } impl Clo for str { fn c(&self) -> usize { self.len() } } impl Clo for i32 { fn c(&self) -> usize { *self as usize } }
impl<'a, W> R<W> where W: Clo + ?Sized + 'a { fn a(&self) -> usize { self.1.c() + self.0 as usize } fn n<X>(self, x: &X) -> usize where X: Clo + ?Sized { x.c() + self.a() } }
impl<W> Clo for R<W> where W: Clo + ?Sized { fn c(&self) -> usize { self.a() + 1 } }
fn f<W: Clo + ?Sized>(r: R<W>, w: &W) -> usize { r.a() + r.c() + r.n(w) }
fn main() { println!("{} {}", f::<str>(R(1, "abc".into()), "de"), f(R(1, Box::new(3)), &4)); }
