// E0425
pub struct K<'a>(Vec<&'a str>); impl<'a> K<'a> { fn n(mut self, x: impl IntoIterator<Item = impl Into<&'a str>>) -> Self { self.0.extend(x.into_iter().map(Into::into)); self } }
fn b() -> Vec<&'static str> { let s = String::new(); let v = a([s.as_str()], 1); v } //~ E0515
fn main() {}
