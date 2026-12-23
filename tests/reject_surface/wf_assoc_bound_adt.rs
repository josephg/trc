struct S<T: Copy>(T); struct N; trait Q { type A: Z<S<N>>; } trait Z<T> {} fn main() {}
