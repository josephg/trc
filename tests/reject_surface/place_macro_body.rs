// The error is in the text of the macro, with the call named below.
macro_rules! add { ($a:expr) => { $a + missing } }
fn main() { let _ = add!(1); }
