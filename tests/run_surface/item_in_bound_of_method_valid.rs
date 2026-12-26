struct Text<'a, D>(&'a str, D); trait Alloc<'a> { type Doc: 'a; fn join<S: Into<Text<'a, Self::Doc>>>(&'a self, s: S) -> Self::Doc; } struct Boxed<'a>(&'a str); struct Al; impl<'a> Alloc<'a> for Al { type Doc = Boxed<'a>; fn join<S: Into<Text<'a, Boxed<'a>>>>(&'a self, s: S) -> Boxed<'a> { s.into().1 } }
fn a<'a, S: Into<Text<'a, Boxed<'a>>>>(s: S) -> Boxed<'a> { Al.join(s) }
fn c<'a>(s: Text<'a, Boxed<'a>>) -> Boxed<'a> { Al.join(s) }
fn main() {}
