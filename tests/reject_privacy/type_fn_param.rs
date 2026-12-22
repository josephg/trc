mod m { pub struct W<T>(pub T); struct P; pub fn f(_w: &W<P>) {} }
fn main() { let _f = m::f; }
