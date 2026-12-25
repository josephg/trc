struct W<S: ?Sized>(u8, S); struct V<S: ?Sized>(W<S>, u8);
fn main() {}
