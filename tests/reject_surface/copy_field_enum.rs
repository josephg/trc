struct D; #[derive(Clone, Copy)] enum U<T> { A(T), B(T, Option<D>) } fn main() {}
