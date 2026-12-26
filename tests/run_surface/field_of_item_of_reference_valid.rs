
 pub trait Cm: 'static {} impl Cm for u8 {} pub trait Wq { type Fe<'w>; fn sh<'l: 'k, 'k>(f: Self::Fe<'l>) -> Self::Fe<'k>; } pub struct F<'w, T>(&'w T);
 impl<T: Cm> Wq for &T { type Fe<'w> = F<'w, T>; fn sh<'l: 'k, 'k>(f: Self::Fe<'l>) -> Self::Fe<'k> { f } }
 struct Q<'w, C: Cm> { a: <&'static C as Wq>::Fe<'w> } struct P<'w, 'b, C: Cm> { a: <&'b C as Wq>::Fe<'w> }
 pub trait Tl<'t> { type Fe<'w>; } impl<'t, T: Cm> Tl<'t> for &T { type Fe<'w> = F<'w, T>; } struct R<'w, 'b, 't, C: Cm> { a: <&'b C as Tl<'t>>::Fe<'w>, m: &'t u8 }
fn a<'w, C: Cm>(f: F<'w, C>) -> Q<'w, C> { Q { a: f } }
fn b<'w, C: Cm>(f: Q<'w, C>) -> F<'w, C> { f.a }
fn d<'w, 'k, C: Cm>(f: Q<'w, C>) -> Q<'k, C> where 'w: 'k { Q { a: <&'static C>::sh(f.a) } }
fn e<'w, 'b, C: Cm>(f: F<'w, C>) -> P<'w, 'b, C> { P { a: f } }
fn g<'w, 'b, 't, C: Cm>(f: F<'w, C>, m: &'t u8) -> R<'w, 'b, 't, C> { R { a: f, m } }
fn main() {}
