#![deny(unused_macro_rules, unused_macros)]
macro_rules! number {
    (one) => { 1 };
    (two) => { 2 }; //~ ERROR rule #2 of macro `number` is never used
    (three) => { number!(one) + 2 };
    (error) => { compile_error!("no such number") };
    ($x:expr) => { $x }; //~ ERROR rule #5 of macro `number` is never used
}
const THREE: u8 = number!(three);
// Only the text of another rule calls it.
macro_rules! outer {
    (a) => { inner!(a) };
    (b) => { inner!(b) }; //~ ERROR rule #2 of macro `outer` is never used
}
macro_rules! inner {
    (a) => { 1 };
    (b) => { 2 }; //~ ERROR rule #2 of macro `inner` is never used
}
#[macro_export]
macro_rules! shared { (a) => {}; (b) => {}; }
#[allow(unused_macro_rules)]
macro_rules! quiet { (a) => {}; (b) => {}; }
macro_rules! items {
    ($n:ident) => { fn $n() {} };
    ($n:ident, $m:ident) => { items!($n); items!($m); };
}
items!(f, g);
fn main() {
    let _: u8 = outer!(a) + THREE;
    quiet!(a);
    shared!(a);
    f();
    g();
}
