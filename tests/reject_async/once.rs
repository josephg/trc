struct T; fn mu(_: impl AsyncFnMut()) {}
fn main() { let t = T; mu(async || drop(t)); }
