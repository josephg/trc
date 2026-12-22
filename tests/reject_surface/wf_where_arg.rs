trait M<T: Copy> {} fn f<T, U>() where T: M<U> {} fn main() {}
