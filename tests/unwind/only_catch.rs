// The only thing about panics in the program is that it could catch one.
// Also with abort
use std::panic::{catch_unwind, AssertUnwindSafe};
fn main() { let r = catch_unwind(AssertUnwindSafe(|| 1)); println!("{}", r.is_ok()); }
