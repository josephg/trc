fn g() -> impl Sized { (h(), 1) } fn h() -> impl Sized { [g()] } fn main() { }
