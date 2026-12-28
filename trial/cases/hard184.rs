use lab::*; struct E1(u8); struct E2(u16);
impl From<E1> for E2 { fn from(e: E1) -> E2 { E2(e.0 as u16 * 100) } }
fn a(n: u8) -> Result<u8, E1> { if n == 0 { Err(E1(3)) } else { Ok(n) } }
fn b(n: u8) -> Result<u8, E2> { let x = a(n)?; Ok(x + a(1)?) }
fn main() { show!(b(4).is_ok()); match b(0) { Ok(_) => {} Err(e) => show!(e.0) } }
