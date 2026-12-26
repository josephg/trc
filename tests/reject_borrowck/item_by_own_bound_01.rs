// E0597
trait Sm: Copy { type M: Copy; type V<'a>: Copy where Self: 'a; fn n(self, m: Self::M) -> Self::M; } struct Me<T>(T); trait Cf { type Cx<S: Sm>; type Ms<S: Sm>; type Mm<S: Sm>; fn no<S: Sm>(c: &Self::Cx<S>, m: Self::Ms<S>) -> Self::Ms<S>; } impl Cf for f32 { type Cx<S: Sm> = S; type Ms<S: Sm> = S::M; type Mm<S: Sm> = Me<S::M>; fn no<S: Sm>(c: &Self::Cx<S>, m: Self::Ms<S>) -> Self::Ms<S> { c.n(m) } }
fn d<'a, S: Sm<M = &'a u8>>(c: S) -> &'a u8 { let z = 1; <f32 as Cf>::no::<S>(&c, &z) } //~ ERROR
fn main() {}
