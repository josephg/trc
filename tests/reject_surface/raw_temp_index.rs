const PAIR: (i32, (i64, &[u8; 2])) = (1, (2, &[3, 4])); const R: &(i32, i64) = &(5, 6); const A: [i32; 2] = [1, 2]; struct Q { a: Box<(u8, u8)>, v: Vec<u8> } fn q() -> Q { loop {} } struct P(u8); struct P2 { a: u8 } fn str(_: &str) -> &(u8, u8) { &(1, 2) } enum E { A }
#[allow(unused)] fn f(x: u8, z: (u8, u8)) { let _ = &raw const q().v[0]; }
fn main() {}
