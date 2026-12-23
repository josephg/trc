trait Off<S = Self> { fn off(&self, o: &S) -> usize; }
trait St { type Ck; }
struct Ck<T>(T); struct A<T>(T);
impl<T> Off for A<T> { fn off(&self, _: &Self) -> usize { 1 } }
impl<T> St for A<T> { type Ck = Ck<Self>; }
impl<T> Off<<A<T> as St>::Ck> for A<T> { fn off(&self, o: &Ck<A<T>>) -> usize { 3 } }
fn main() { let a = A(2); println!("{} {}", Off::<Ck<A<i32>>>::off(&a, &Ck(A(1))), a.off(&Ck(A(1)))); }
