trait Off<S = Self> { fn off(&self, o: &S) -> usize; }
trait St { type Ck; fn ck(&self) -> Self::Ck; }
struct Ck<T>(T); #[derive(Clone, Copy)] struct A<T>(T);
impl<T> Off for A<T> { fn off(&self, _: &Self) -> usize { 1 } }
impl<T: Copy> St for A<T> { type Ck = Ck<Self>; fn ck(&self) -> Ck<Self> { Ck(*self) } }
impl<T: Copy> Off<<A<T> as St>::Ck> for A<T> { fn off(&self, o: &<A<T> as St>::Ck) -> usize { { let c: Ck<A<T>> = self.ck(); let o: &Ck<A<T>> = o; c.off(o) + 3 } } }
impl<I> Off for Ck<I> where I: Off { fn off(&self, o: &Self) -> usize { self.0.off(&o.0) } }
fn main() { println!("{}", A(2).off(&A(3).ck())); }
