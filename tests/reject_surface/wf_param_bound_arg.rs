trait M<T: Copy> {} fn f<T: M<U>, U>() {} fn main() {}
