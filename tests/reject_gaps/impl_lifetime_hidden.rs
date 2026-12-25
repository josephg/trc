trait Extend { fn extend<'a: 'a>(_: &'a str) -> (impl Sized + 'a, &'static str); }
impl Extend for () { fn extend<'a: 'a>(s: &'a str) -> (Option<&'static &'a ()>, &'static str) where 'a: 'static { (None, s) } }
fn main() {}
