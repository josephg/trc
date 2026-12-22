fn g() -> impl Sized { let x = g(); move || { let _y = &x; } } fn main() { }
