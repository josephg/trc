// `...` in the patterns of 2015 and 2018, also those of macros used in 2021.
//@ a.rs: ; --edition 2018
pub const A: i64 = 10; pub mod m { pub const B: i64 = 16; }
pub fn f(x: i64) -> i64 { match x { A...m::B => 1, -13 ... -10 => 2, 1...3 | 5 => 3, _ => 0 } }
pub fn g(c: char) -> i64 { if let 'a'...'f' = c { 1 } else { 0 } }
#[macro_export] macro_rules! r { ($x:expr) => { match $x { 1...3 => 1, _ => 0 } }; (p $x:expr, $p:pat) => { matches!($x, $p) as i64 }; (q $x:expr) => { $crate::r!(p $x, 4...6) } }
//@ main.rs: a io
fn main() { for x in -14..18 { io::n(a::f(x)); } io::n(a::g('c') + a::g('g')); io::n(a::r!(2) + a::r!(4)); io::n(a::r!(q 5) * 10 + a::r!(q 7)); }
//@ expected
0
2
2
2
2
0
0
0
0
0
0
0
0
0
0
3
3
3
0
3
0
0
0
0
1
1
1
1
1
1
1
0
1
1
10
