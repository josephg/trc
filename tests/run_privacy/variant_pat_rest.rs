mod m { struct P; pub enum E { A(P), B } pub fn e() -> E { E::B } }
fn main() { match m::e() { m::E::A(..) => {} m::E::B => {} } }
