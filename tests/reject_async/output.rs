fn g(_: impl AsyncFn() -> i32) {}
fn main() { g(async || "a"); }
