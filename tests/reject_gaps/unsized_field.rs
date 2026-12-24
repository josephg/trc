struct V<T>(fn(*mut T)); struct W<D: ?Sized>(V<D>); fn main() {}
