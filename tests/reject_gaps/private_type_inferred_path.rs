trait D { fn f(self); } mod m { struct P; impl crate::D for &P { fn f(self) {} } } fn r<T>() -> &'static T { loop {} } fn main() { D::f(r()); }
