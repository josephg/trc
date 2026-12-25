struct W<S: ?Sized>(u8, S); fn a<S: ?Sized>(_: &Vec<W<S>>) {}
fn main() {}
