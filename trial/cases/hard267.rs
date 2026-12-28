use lab::*; macro_rules! dbl { ($x:ident) => { { let y = $x; $x + y } } } macro_rules! with { ($n:ident, $b:block) => { { let $n = 5; $b } } }
fn main() { let y = 3; show!(dbl!(y)); let r = with!(z, { z + y }); show!(r); }
