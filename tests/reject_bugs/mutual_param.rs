struct A<T>(B<T>); struct B<T>(Option<&'static A<T>>); fn main() {}
