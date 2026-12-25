trait T { fn a<S: ?Sized>(&self, _: &Vec<(u8, S)>); }
fn main() {}
