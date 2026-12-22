struct A<T> { x: T, y: B<T> } struct B<T> { z: A<T> } fn main() {}
