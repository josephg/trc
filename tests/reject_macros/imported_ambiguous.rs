// What two calls of an imported macro define under one name is ambiguous, here with one written in between.
mod q { macro_rules! i { () => { macro_rules! n { () => { 1 } } } } pub(crate) use i; }
use q::i;
i!();
macro_rules! n { () => { 2 } }
i!();
fn main() { let _ = n!(); } //~ ERROR
