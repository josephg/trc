struct Any<X: ?Sized>(X); fn main() { let _ = Any::<str>; }
