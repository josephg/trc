trait Tr { type A; } #[derive(Clone, Copy)] struct A<T: Tr>(T, B<T>); #[derive(Clone)] struct B<T>(T); fn main() {}
