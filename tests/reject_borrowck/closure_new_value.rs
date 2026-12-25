// E0502
// The new value has the type of the closure, too, and with it the lifetimes that the drop of the old one uses: they live on.
struct D<'a>(&'a String);
impl Drop for D<'_> { fn drop(&mut self) {} }
impl D<'_> { fn len(&self) -> usize { self.0.len() } }
fn main() {
    let mut w = String::new();
    let mut f = None;
    { let l = D(&w); f = Some(move || l.len()); }
    f = None;
    w.push('a'); //~ ERROR
}
