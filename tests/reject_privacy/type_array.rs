mod m { #[derive(Clone, Copy)] struct P; pub fn f() -> [P; 2] { [P; 2] } }
fn main() { m::f(); }
