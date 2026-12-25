trait A { type Q; } impl<T> A for T { type Q = u8; } pub trait F { type O; } impl<T: A> F for Vec<T> { type O = T::Q; } fn main() {}
