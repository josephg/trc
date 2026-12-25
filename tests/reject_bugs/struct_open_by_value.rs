struct W<S: ?Sized>(u8, S); fn a<S: ?Sized>(_: W<S>) {}
fn main() {}
