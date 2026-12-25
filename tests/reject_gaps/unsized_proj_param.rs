struct V<T>(fn(*mut T)); fn f<T: std::ops::Deref>(_: V<T::Target>) {} fn main() {}
