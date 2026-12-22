struct S<T: Iterator<Item: Copy>>(T); struct N; fn main() { S([N].into_iter()); }
