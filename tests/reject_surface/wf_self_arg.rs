trait M<T: Copy> {} trait B { fn f<A>(&self) where A: M<Self>, Self: Sized; } fn main() {}
