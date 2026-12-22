trait T<V> {} struct A; struct B; impl<V> T<V> for A where A: T<V>, B: T<V> {} impl<V> T<V> for B where A: T<V> {} fn i<X: T<V>, V>() {} fn main() { i::<A, _>(); }
