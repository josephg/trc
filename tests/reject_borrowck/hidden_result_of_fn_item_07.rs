// lifetime

 fn hide<'a>(s: &'a String) -> impl Fn() -> usize + 'a { move || s.len() } fn all<T>(s: T) -> impl Sized { s } async fn wait(s: &String) -> usize { s.len() } async fn done(s: String) -> usize { s.len() } fn list<I: IntoIterator>(i: I) -> Vec<I::Item> { i.into_iter().collect() }
fn j<'a>(v: Vec<&'a String>) -> Vec<impl Fn() -> usize + 'static> { list(v.into_iter().map(hide)) } //~ ERROR
fn main() {}
