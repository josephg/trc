pub struct K<'a>(Vec<&'a str>); impl<'a> K<'a> { fn n(mut self, x: impl IntoIterator<Item = impl Into<&'a str>>) -> Self { self.0.extend(x.into_iter().map(Into::into)); self } }
fn a<'a>(x: impl IntoIterator<Item = impl Into<&'a str>>, y: impl Copy) -> Vec<&'a str> { let _ = y; x.into_iter().map(|a| a.into()).collect() }
fn d<'a>(s: &'a str) -> K<'a> { K(vec![]).n([s, "a"]) }
fn main() {}
