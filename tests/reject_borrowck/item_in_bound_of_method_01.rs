// lifetime
struct Text<'a, D>(&'a str, D); trait Alloc<'a> { type Doc: 'a; fn join<S: Into<Text<'a, Self::Doc>>>(&'a self, s: S) -> Self::Doc; } struct Boxed<'a>(&'a str); struct Al; impl<'a> Alloc<'a> for Al { type Doc = Boxed<'a>; fn join<S: Into<Text<'a, Boxed<'a>>>>(&'a self, s: S) -> Boxed<'a> { s.into().1 } }
fn d<'a>(s: Text<'static, Boxed<'a>>) -> Boxed<'static> { Al.join(s) } //~ ERROR
fn main() {}
