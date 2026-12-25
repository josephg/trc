// `Same<R1, R2>` names a type that only a later bound makes one.
trait Dim { const N: u32; }
struct A1; struct A2; impl Dim for A1 { const N: u32 = 1; } impl Dim for A2 { const N: u32 = 2; }
struct Con;
trait Rows<A: Dim, B: Dim> { type R: Dim; }
impl<D: Dim> Rows<D, D> for Con { type R = D; }
struct Def;
trait Alloc<R: Dim> { fn n() -> u32; } impl<R: Dim> Alloc<R> for Def { fn n() -> u32 { R::N } }
type Shape<A, B> = <Con as Rows<A, B>>::R;
trait Same<A: Dim, B: Dim>: Alloc<A> + Alloc<Shape<A, B>> where Con: Rows<A, B> {}
impl<A: Dim, B: Dim> Same<A, B> for Def where Def: Alloc<A> + Alloc<Shape<A, B>>, Con: Rows<A, B> {}
trait Sup<T> { fn sup(&self) -> u32; }
struct M<R>(R);
impl<R1, R2> Sup<M<R2>> for M<R1> where R1: Dim, R2: Dim, Def: Alloc<R2> + Alloc<R1> + Same<R1, R2>, Con: Rows<R1, R2> { fn sup(&self) -> u32 { <Def as Alloc<R1>>::n() } }
fn main() { println!("{}", Sup::<M<A2>>::sup(&M(A2))); }
