// A constant with the name of its struct; assignment to a part of the value of a block.
#[derive(PartialEq, Eq, Debug)] struct Empty3 {}
#[allow(non_upper_case_globals)] const Empty3: Empty3 = Empty3 {};
#[allow(unused)] struct P { x: u8, y: (u8, u8) } fn f() -> P { P { x: 1, y: (2, 3) } }
fn main() { let e3: Empty3 = Empty3 {}; let e4: Empty3 = Empty3; println!("{:?} {:?}", e3, e4); match e3 { Empty3 {} => {} } match e4 { Empty3 => {} } match Empty3 { Empty3 { .. } => {} } { f() }.x = 1; { f() }.y.0 += 1; unsafe { f() }.x = 3; match 1 { _ => f() }.x = 1; }
