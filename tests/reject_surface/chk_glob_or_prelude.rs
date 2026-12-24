// error: `env` is ambiguous
// A macro from a glob import must not hide one that is built in.
mod m { macro_rules! env { ($e:expr) => { $e } } pub(crate) use env; }
use m::*;
fn main() { let _ = env!("PATH"); }
