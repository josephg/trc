// `m! {..}` at the start of an `expr` fragment is an operand, also where a statement could start.
extern "C" { fn putchar(c: i32) -> i32; }
fn out(n: i32) { unsafe { if n > 9 { out(n / 10); } putchar(48 + n % 10); } }
macro_rules! five { () => { 5 } }
#[macro_export]
macro_rules! eight { () => { 8 } }
macro_rules! block { ($e:expr) => { { $e } } }
macro_rules! after { ($e:expr) => { { let _a = 1; $e } } }
macro_rules! id { ($e:expr) => { $e } }
macro_rules! nest { ($e:expr) => { id!{$e} } }
fn main() {
    out(block!(five!{} ^ 3)); out(after!(five!{} - 3)); out(after!(crate::eight!{} - 3));
    out(block!(five!{})); out(block!(five!() ^ 3)); out(nest!(id!{4} * 3) - 1);
    unsafe { putchar(10); }
}
