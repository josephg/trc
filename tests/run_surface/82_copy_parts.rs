// Structs that are not `Copy` but of which all parts are, by the bounds: nothing is left to drop in a `const fn` that takes them apart.
trait D { fn d(&self) -> u8; } impl D for u8 { fn d(&self) -> u8 { *self } }
struct P<'a, F: D, T: ?Sized>(&'a T, F); struct Q<'a, F: D, B: D, T: ?Sized>(&'a T, F, B); enum E<T> { A(T, u8), B([T; 2]), C { t: (T, T) } }
impl<'a, F: D + Copy, T: ?Sized> P<'a, F, T> { const fn on<B: D>(self, b: B) -> Q<'a, F, B, T> { let Self(i, f) = self; Q(i, f, b) } const fn f(self) -> F { self.1 } }
impl<T: Copy> E<T> { const fn n(self) -> T { match self { E::A(t, _) => t, E::B([_, t]) => t, E::C { t } => t.0 } } const fn gone(self) {} }
struct Z<'a>(&'a std::cell::Cell<u8>); impl D for Z<'_> { fn d(&self) -> u8 { 9 } } impl Drop for Z<'_> { fn drop(&mut self) { self.0.set(self.0.get() + 1); } }
fn main() {
    let c = std::cell::Cell::new(0); { let q = P("abc", 3u8).on(Z(&c)); println!("{} {} {}", q.0, q.1, q.2.d()); } println!("{}", c.get());
    println!("{} {} {} {}", P(&1, 4u8).f(), E::A(1, 2).n(), E::B(['a', 'b']).n(), E::C { t: (1.5, 2.5) }.n()); E::A("x", 1).gone();
}
