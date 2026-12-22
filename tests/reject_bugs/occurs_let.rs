enum C<T> { A(T) } fn main() { let c; c = C::A(c); match c { C::A::<isize>(_) => {} } }
