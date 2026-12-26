// E0515
pub trait Up<'a> { fn g(&self) -> &'a str; } pub fn n<'a, T: Up<'a>>(t: T) -> &'a str { t.g() } pub struct Ev; impl Up<'static> for Ev { fn g(&self) -> &'static str { "" } } pub struct Any; impl<'x> Up<'x> for Any { fn g(&self) -> &'x str { "" } } pub struct Of<'q>(&'q str); impl<'q> Up<'q> for Of<'q> { fn g(&self) -> &'q str { self.0 } }
pub trait R<'a> { type A; } impl<'a, T: 'a> R<'a> for T { type A = &'a T; } fn o<'a, T: 'a>() {}
fn e() -> &'static str { let s = String::new(); let r = n(Of(&s)); r } //~ E0515
fn main() {}
