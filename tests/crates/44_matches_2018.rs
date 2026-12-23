// `matches!` takes `|` also where `$p:pat` of the crate itself does not; so does `matches!` in a macro of a crate of 2015.
//@ a.rs: ; --edition 2015
#[macro_export] macro_rules! vowel { ($e:expr) => { matches!($e, 'a' | 'e' | 'i') } }
//@ main.rs: a io ; --edition 2018
extern crate a;
macro_rules! own { ($p:pat | 5) => { 1 }; }
fn main() { let c = 'a'; io::n(matches!(c, 'a' | 'b') as i64); io::n(matches!((c, 1), | ('b', 1) | ('a', 1) if c > 'A') as i64); io::n(matches!(c, 'x' | 'y',) as i64); io::n(own!(4 | 5)); io::n(a::vowel!('e') as i64); }
//@ expected
1
1
0
1
1
