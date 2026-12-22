trait Foo {} impl<F> Foo for F where F: FnMut(&()) {} struct Bar<F> { f: F } impl<F> Foo for Bar<F> where F: {} fn a<F>(_: F) where Bar<F>: Foo {} fn main() { a(|_| ()); }
