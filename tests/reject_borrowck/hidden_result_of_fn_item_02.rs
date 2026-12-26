// E0502

 fn hide<'a>(s: &'a String) -> impl Fn() -> usize + 'a { move || s.len() } fn all<T>(s: T) -> impl Sized { s } async fn wait(s: &String) -> usize { s.len() } async fn done(s: String) -> usize { s.len() } fn list<I: IntoIterator>(i: I) -> Vec<I::Item> { i.into_iter().collect() }
fn c(w: &mut Vec<String>) { let l: Vec<_> = w.iter().map(hide).collect(); w.clear(); let _n = l.len(); } //~ ERROR
fn main() {}
