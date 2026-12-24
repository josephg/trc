struct V<T>(fn(*mut T)); trait H<D: ?Sized> { const A: V<D>; } fn main() {}
