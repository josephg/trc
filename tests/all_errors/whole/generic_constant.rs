// In the signature of a fn, whose types are read before all bodies.
struct Sized4<const N: u8>;
fn constants(_: Sized4<true>) {}

fn main() {}
