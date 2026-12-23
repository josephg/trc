trait Off<S = Self> { fn off(&self, o: &S) -> usize; }
struct Ck<T>(T); struct A<T>(T);
impl<T> Off for A<T> { fn off(&self, _: &Self) -> usize { 1 } }
impl<T> Off<Ck<A<T>>> for A<T> { fn off(&self, _: &Ck<A<T>>) -> usize { 2 } }
impl<I> Off for Ck<I> where I: Off { fn off(&self, o: &Self) -> usize { self.0.off(&o.0) } }
fn f<T>(a: &Ck<A<T>>) -> usize { a.off(a) }
fn g<T>(a: &Ck<A<T>>) -> usize { Off::<Ck<A<T>>>::off(a, a) }
fn main() { println!("{} {}", f(&Ck(A(2))), g(&Ck(A(2)))); }
