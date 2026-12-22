// cannot use unsized non-slice type `U` in constant patterns
fn num(n: usize) { let _ = n; }
#[derive(PartialEq, Eq)] struct U(str); const R: &U = U::f("root"); impl U { const fn f(raw: &str) -> &U { union T<'a> { raw: &'a str, typed: &'a U } unsafe { T { raw }.typed } } } fn f(x: &U) -> bool { match x { R => true, _ => false } } fn main() {}
