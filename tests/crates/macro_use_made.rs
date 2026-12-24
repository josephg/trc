//@ a.rs: io
#[macro_export] macro_rules! one { () => { io::s("one\n") } }
#[macro_export] macro_rules! two { () => { io::s("two\n") } }
#[macro_export] macro_rules! three { () => { io::s("three\n") } }
//@ b.rs: io
#[macro_export] macro_rules! four { () => { io::s("four\n") } }
//@ main.rs: a b io
// `#[macro_use] extern crate` that a macro makes: for all of the crate, also in front of it.
macro_rules! when { ($(#[cfg($c:meta)])? { $($t:tt)* }) => { $(#[cfg($c)])? when! { @ $($t)* } }; (@ $($t:tt)*) => { $($t)* } }
fn before() { one!(); m::two!(); four!(); }
when! { #[cfg(not(no))] { #[macro_use(one, three)] extern crate a; use a as m; #[macro_use] extern crate b; } }
mod inner { pub fn f() { three!(); four!(); } }
fn main() { before(); inner::f(); one!(); }
//@ expected
one
two
four
three
four
one
