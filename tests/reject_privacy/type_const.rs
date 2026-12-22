mod m { #[derive(Clone, Copy)] struct P; pub const C: P = P; }
fn main() { m::C; }
