
 fn hide<'a>(s: &'a String) -> impl Fn() -> usize + 'a { move || s.len() } fn all<T>(s: T) -> impl Sized { s } async fn wait(s: &String) -> usize { s.len() } async fn done(s: String) -> usize { s.len() } fn list<I: IntoIterator>(i: I) -> Vec<I::Item> { i.into_iter().collect() }
fn a() {}
fn h(w: &mut Vec<String>) { let l = list(w.drain(..).map(done)); w.clear(); let _n = l.len(); }
fn i<'a>(v: Vec<&'a String>) -> Vec<impl Fn() -> usize + 'a> { list(v.into_iter().map(hide)) }
fn k(w: &mut Vec<String>) { let l: Vec<_> = w.iter().map(hide).collect(); drop(l); w.clear(); }
fn l(w: &mut Vec<String>) { let l = list(w.iter().map(wait)); drop(l); w.clear(); }
fn m(w: &mut Vec<String>) { let l: Vec<_> = w.iter().map(all).collect(); drop(l); w.clear(); }
fn main() {}
