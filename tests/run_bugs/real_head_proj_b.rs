trait Off<S = Self> { fn off(&self, o: &S) -> usize; }
struct Ck<T>(T); struct A<T>(T);
impl<T> Off for A<T> { fn off(&self, _: &Self) -> usize { 1 } }
impl<T> Off<Ck<T>> for A<T> { fn off(&self, o: &Ck<T>) -> usize { let _ = &o.0; 2 } }
impl<I> Off for Ck<I> where I: Off { fn off(&self, o: &Self) -> usize { self.0.off(&o.0) } }
fn main() { println!("{} {}", Ck(A(1u8)).off(&Ck(A(2))), A(2).off(&Ck(3))); }
