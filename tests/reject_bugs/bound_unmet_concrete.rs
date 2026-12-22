trait M<T: Copy> {} struct NC; fn f<T: M<NC>>() {} fn main() {}
