// What a macro defines in a module ends with it, also if the macro is known only by an import.
mod q { macro_rules! i { () => { macro_rules! n { () => { 1 } } } } pub(crate) use i; }
mod r { use crate::q::i; i!(); pub fn f() -> i32 { n!() } }
fn main() { let _ = r::f() + n!(); } //~ ERROR
