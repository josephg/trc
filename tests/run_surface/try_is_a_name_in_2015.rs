// edition: 2015
struct S; impl S { fn try(&mut self) -> bool { let try = 1; match try { 1 => true, _ => false } } }
fn try(x: u8) -> u8 { x } struct T { try: u8 }
fn main() { let try = 2; let a = try + try; if try == 2 { println!("{} {} {}", a, S.try(), T { try: try }.try) } let v = [try, 3]; println!("{:?}", v); }
