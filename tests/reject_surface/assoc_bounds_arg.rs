fn f<I: Iterator<Item: Copy>>(_: I) {} struct N; fn main() { f([N].into_iter()); }
