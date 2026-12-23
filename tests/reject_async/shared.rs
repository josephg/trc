fn sh(_: impl AsyncFn()) {}
fn main() { let mut n = 1; sh(async || n += 1); }
