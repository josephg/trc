// E0505
struct Text<'a, D>(&'a str, D); trait Alloc<'a> { type Doc: 'a; fn join<S: Into<Text<'a, Self::Doc>>>(&'a self, s: S) -> Self::Doc; } struct Boxed<'a>(&'a str); struct Al; impl<'a> Alloc<'a> for Al { type Doc = Boxed<'a>; fn join<S: Into<Text<'a, Boxed<'a>>>>(&'a self, s: S) -> Boxed<'a> { s.into().1 } }
fn e(s: String) -> usize { let t = Text("", Boxed(&s)); let d = Al.join(t); drop(s); d.0.len() } //~ ERROR
fn main() {}
