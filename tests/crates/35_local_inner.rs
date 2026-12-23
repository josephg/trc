// `#[macro_export(local_inner_macros)]`: macros called by name in the rules are those of that crate; names that the caller gave are the caller's.
//@ a.rs
#[macro_export] macro_rules! one { () => { 1 } }
#[macro_export(local_inner_macros)] macro_rules! two { () => { one!() + 1 }; (it $h:ident) => { $h!() + one!() }; (deep $h:ident) => { two!(it $h) + $h!() } }
#[macro_export(local_inner_macros)] macro_rules! items { () => { mk!(S); } }
#[macro_export] macro_rules! mk { ($n:ident) => { pub struct $n; } }
#[macro_export(local_inner_macros)] macro_rules! bang { ($($t:tt)*) => { count!($($t)*) } }
#[macro_export] macro_rules! count { () => { 0 }; ($a:tt $($t:tt)*) => { 1 + $crate::count!($($t)*) } }
//@ main.rs: a io
macro_rules! one { () => { 100 } }
macro_rules! mine { () => { 1000 } }
a::items!();
fn main() { let _ = S; io::n(a::two!()); io::n(a::two!(it one)); io::n(a::two!(deep mine)); io::n(a::bang!(a b c)); }
//@ expected
2
101
2001
3
