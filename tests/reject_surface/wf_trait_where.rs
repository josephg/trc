trait M where for<'a> &'a Self: Copy, u8: K<Self>, Self: Sized {} trait K<T> {} fn f<T: M>() {} fn main() {}
