struct V<T>(fn(*mut T)); trait H<D: ?Sized> { fn a() -> V<D>; } fn main() {}
