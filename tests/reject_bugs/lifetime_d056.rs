trait X { type Y<'a> where Self: 'a; fn f() -> Self::Y<'_>; } fn main() {}
