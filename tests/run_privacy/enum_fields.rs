mod m { pub enum E { A { x: u32 }, B(u32) } }
fn main() { let mut i = 0; while i < 2 { let e = i; i += 1; let e = if e == 0 { m::E::A { x: 1 } } else { m::E::B(2) }; match e { m::E::A { x } => { let _y = x; } m::E::B(x) => { let _y = x; } } } }
