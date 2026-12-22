trait T { fn q(&self) {} } fn f<T: T>(t: T) {} fn main() {}
