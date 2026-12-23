struct S; impl PartialEq for S { fn eq(&self, o: &S) -> bool { true } } fn main() { assert_eq!(S, S); }
