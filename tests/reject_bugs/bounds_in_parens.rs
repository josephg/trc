trait X {} fn f<T: (X + Copy)>(t: T) {} fn main() {}
