mod m { pub struct S(u32); }
fn ap<F: Fn(u32) -> m::S>(f: F) { f(1); }
fn main() { ap(m::S); }
