// Only `macro_rules!` has a name behind it.
#[cfg(false)]
macro_rules! fine { () => {} }
#[cfg(false)]
assert_eq! fine { () => {} } //~ ERROR expected one of `(`, `[`, or `{`, found `fine`

fn main() {}
