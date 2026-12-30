// edition: 2024
// Values that may need a drop, by the ways that lead there.
const _A: Option<Vec<i32>> = { let y: Option<Vec<i32>> = None; let x = Some(Vec::new()); if true { x } else { x } };
const _B: Option<Vec<i32>> = { let x = Some(Vec::new()); match () { () => x } };
const _C: Option<Vec<i32>> = { let mut some = Some(Vec::new()); let mut tmp = None; let mut i = 0; while i < 10 { tmp = some; some = None; some = tmp; tmp = None; i += 1; } some };
fn main() { println!("{:?} {:?} {:?}", _A, _B, _C); }
