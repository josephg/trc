#[cfg(not(overflow_checks))] //~ ERROR `cfg(overflow_checks)` is experimental
fn f() {}
fn main() {}
