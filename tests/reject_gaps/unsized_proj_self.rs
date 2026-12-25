struct V<T>(fn(*mut T)); trait H { type A: ?Sized; fn f(_: &V<Self::A>); } fn main() {}
