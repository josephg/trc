struct U<S>(S); impl<S1: AsRef<str>, S2: AsRef<str>> PartialEq<U<S2>> for U<S1> { fn eq(&self, o: &U<S2>) -> bool { self.0.as_ref().len() == o.0.as_ref().len() } }
fn f<S1: AsRef<str>, S2: AsRef<str>>(x: &S1, y: &U<S2>, z: &U<S1>) -> bool { &U(x.as_ref()) == y && y == &U(x.as_ref()) && U(x.as_ref()) == *z }
fn main() { println!("{}", f(&"ab", &U("cd"), &U("ef"))); }
