// Definitions of macros that are off do not replace earlier ones; modules that are off end no scope.
extern "C" { fn putchar(c: i32) -> i32; }
fn digits(n: i64) { if n >= 10 { digits(n / 10); } unsafe { putchar(48 + (n % 10) as i32); } }
pub fn p(n: i64) { if n < 0 { unsafe { putchar(45); } digits(-n); } else { digits(n); } unsafe { putchar(32); } }
macro_rules! v { () => { 1 } }
#[cfg(off)] macro_rules! v { () => { 2 } }
fn a() -> i64 { v!() }
#[cfg(off)] #[macro_use] mod m { macro_rules! v { () => { 3 } } }
fn b() -> i64 { v!() }
#[cfg(not(off))] #[macro_use] mod m { #[cfg(off)] macro_rules! v { () => { 4 } } #[cfg(all())] macro_rules! w { () => { v!() + 4 } } }
#[cfg(off)] #[macro_export] macro_rules! ex { () => { 5 } }
#[cfg(not(off))] #[macro_export] macro_rules! ex { () => { 6 } }
fn main() { p(a()); p(b()); p(w!()); p(crate::ex!()); #[cfg(off)] macro_rules! v { () => { 7 } } p(v!()); }
