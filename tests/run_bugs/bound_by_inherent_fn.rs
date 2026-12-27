// Constants in the bounds of traits call what an inherent impl has.
struct S; impl S { const fn n() -> usize { 3 } }
trait Len<const N: usize> { fn len(&self) -> usize { N } }
struct A; impl Len<3> for A {}
trait Has { type X: Len<{ S::n() }>; fn x(&self) -> Self::X; }
impl Has for u8 { type X = A; fn x(&self) -> A { A } }
fn f<T: Has>(t: T) -> usize { t.x().len() }
fn g<T: Len<{ S::n() }>>(t: T) -> usize { t.len() }
fn main() { println!("{} {}", f(1u8), g(A)); }
