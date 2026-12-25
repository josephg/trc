trait D { fn f(&self); } mod m { struct P; impl crate::D for [P; 0] { fn f(&self) {} } } fn main() { [].f(); }
