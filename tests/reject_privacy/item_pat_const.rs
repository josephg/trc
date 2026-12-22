mod m { const C: u32 = 1; }
fn main() { match 1u32 { m::C => {} _ => {} } }
