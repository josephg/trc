use lab::*; macro_rules! sum { ($($e:expr),*) => { 0 $(+ $e)* }; }
macro_rules! make { ($($n:ident: $e:expr;)*) => { $( let $n = $e; )* } }
fn main() { show!(sum!(1, 2 * 3, 4), sum!()); make! { a: 1u8; b: "z"; } show!(a, b); }
