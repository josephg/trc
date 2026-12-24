#[derive(Eq)] struct S<T>(T); impl<T: Clone> PartialEq for S<T> { fn eq(&self, _: &Self) -> bool { true } } fn main() { let _ = S(1); }
