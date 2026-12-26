// lifetime

 pub trait Cm: 'static {} impl Cm for u8 {} pub trait Wq { type Fe<'w>; fn sh<'l: 'k, 'k>(f: Self::Fe<'l>) -> Self::Fe<'k>; } pub struct F<'w, T>(&'w T);
 impl<T: Cm> Wq for &T { type Fe<'w> = F<'w, T>; fn sh<'l: 'k, 'k>(f: Self::Fe<'l>) -> Self::Fe<'k> { f } }
 struct Q<'w, C: Cm> { a: <&'static C as Wq>::Fe<'w> } struct P<'w, 'b, C: Cm> { a: <&'b C as Wq>::Fe<'w> }
 pub trait Tl<'t> { type Fe<'w>; } impl<'t, T: Cm> Tl<'t> for &T { type Fe<'w> = F<'w, T>; } struct R<'w, 'b, 't, C: Cm> { a: <&'b C as Tl<'t>>::Fe<'w>, m: &'t u8 }
fn h<'w, 'b, 't, C: Cm>(f: F<'t, C>, m: &'t u8) -> R<'w, 'b, 't, C> { R { a: f, m } } //~ ERROR
fn main() {}
