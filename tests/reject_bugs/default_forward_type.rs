struct A<T: Q<u8>= B<U>, U = u8>(T, U); trait Q<X> {} struct B<T>(T); fn main() {}
