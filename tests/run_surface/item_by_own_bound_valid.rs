trait Sm: Copy { type M: Copy; type V<'a>: Copy where Self: 'a; fn n(self, m: Self::M) -> Self::M; } struct Me<T>(T); trait Cf { type Cx<S: Sm>; type Ms<S: Sm>; type Mm<S: Sm>; fn no<S: Sm>(c: &Self::Cx<S>, m: Self::Ms<S>) -> Self::Ms<S>; } impl Cf for f32 { type Cx<S: Sm> = S; type Ms<S: Sm> = S::M; type Mm<S: Sm> = Me<S::M>; fn no<S: Sm>(c: &Self::Cx<S>, m: Self::Ms<S>) -> Self::Ms<S> { c.n(m) } }
fn a<S: Sm>(c: S, m: S::M) -> S::M { <f32 as Cf>::no::<S>(&c, m) }
fn b<T: Cf, S: Sm>(c: &T::Cx<S>, m: T::Ms<S>) -> T::Ms<S> { let r = T::no::<S>(c, m); r }
fn c<S: Sm>(m: S::M) -> <f32 as Cf>::Mm<S> { Me(m) }
fn e<'a, S: Sm<M = &'a u8>>(c: S, z: &'a u8) -> &'a u8 { <f32 as Cf>::no::<S>(&c, z) }
fn main() {}
