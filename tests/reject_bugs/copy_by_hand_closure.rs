// A copy of what holds a `String` moves it, also if `Copy` is written by hand.
struct L<F> { f: F }
impl<F: Copy> Copy for L<F> {} impl<F: Clone> Clone for L<F> { fn clone(&self) -> Self { L { f: self.f.clone() } } }
fn a() { let n = String::from("x"); let x = L { f: move || n.len() }; let w = x; println!("{}", (x.f)() + (w.f)()); }
fn main() { a(); }
