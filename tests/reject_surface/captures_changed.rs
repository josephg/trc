fn call(f: impl Fn()) { f() } fn main() { let mut v = vec![1, 2]; call(|| v[0] = 3); }
