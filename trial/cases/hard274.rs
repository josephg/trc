use lab::*; struct E(u8); impl From<bool> for E { fn from(b: bool) -> E { E(b as u8 + 1) } }
fn a(n: u8) -> Result<u8, bool> { if n > 3 { Err(n > 5) } else { Ok(n) } }
fn b(n: u8) -> Result<u8, E> { let x = a(n)?; let y = a(x + 2).map_err(|b| if b { E(9) } else { E(8) })?; Ok(x + y) }
fn main() { for n in 0..7 { match b(n) { Ok(x) => show!("ok", x), Err(E(c)) => show!("err", c) } } }
