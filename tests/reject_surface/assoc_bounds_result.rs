struct N; fn f() -> impl Iterator<Item: Copy> { [N].into_iter() } fn main() { f(); }
