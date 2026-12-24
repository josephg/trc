struct S; impl S { fn f<'a>(&'a self) where &'a mut String: Clone {} }
fn main() { S.f(); S::f(&S); }
