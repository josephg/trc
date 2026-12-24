trait P { type O; } impl<T: ?Sized> P for Box<T> { type O = T; } fn main() {}
