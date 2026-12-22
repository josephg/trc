trait T { fn q(&self) {} } fn f<U, T>(t: U) where U: T {} fn main() {}
