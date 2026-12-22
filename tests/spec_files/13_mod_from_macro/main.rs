// `mod x;` made by macros: names, attributes and visibility from the arguments, repetitions, nested macros, inside inline modules.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
macro_rules! one { ($n:ident) => { mod $n; } }
macro_rules! many { ($($(#[$a:meta])* $v:vis $n:ident;)*) => { $($(#[$a])* $v mod $n;)* } }
macro_rules! items { ($($i:item)*) => { $($i)* } }
macro_rules! nest { ($n:ident $($t:tt)*) => { pub mod $n { $($t)* } } }
macro_rules! outer { ($($n:ident)*) => { $(one!($n);)* } }
one!(a);
many! { b; pub c; #[cfg(any())] missing; #[path = "other/d.rs"] pub(crate) d; }
items! { mod e; #[allow(dead_code)] mod f { pub mod g; } #[cfg(any())] mod missing2; }
nest! { h pub mod i; #[path = "o.rs"] pub mod j; }
outer!(k l);
fn main() { p(a::n()); p(b::n()); p(c::n()); p(d::n()); p(e::n()); p(f::g::n()); p(h::i::n()); p(h::j::n()); p(k::n()); p(l::n()); }
