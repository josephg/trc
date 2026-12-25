trait Tr<T> { fn f(&self) {} } impl<T: ?Sized> Tr<T> for () {} fn main() {}
