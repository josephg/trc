trait M<T: Copy> {} fn b<T, U>() where T: M<U> {} fn main() {}
