trait P { type O; } impl<T: ?Sized> P for T { type O = Self; } fn main() {}
