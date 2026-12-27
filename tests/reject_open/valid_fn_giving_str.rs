// A pointer to a fn may name a result without a size, as long as nobody calls it.
fn f(_: fn() -> str) {}

fn main() {}
