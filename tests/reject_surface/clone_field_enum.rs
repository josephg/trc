struct D; #[derive(Clone)] enum U<T> { A(T), B(T, Option<D>) } fn main() {}
