struct S; impl S { fn a(&self) { fn b() -> Self { S } b(); } } fn main() { S.a(); }
