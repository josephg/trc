// E0425
pub struct K<'a>(Vec<&'a str>); impl<'a> K<'a> { fn n(mut self, x: impl IntoIterator<Item = impl Into<&'a str>>) -> Self { self.0.extend(x.into_iter().map(Into::into)); self } }
fn c(s: &str) -> usize { a([s], 1).len() } //~ ERROR
fn main() {}
