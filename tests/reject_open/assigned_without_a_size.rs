// What stands on the left of `=` needs a size, also behind a reference.
struct Fat<T: ?Sized> { n: u8, last: T }
fn field(to: &mut Fat<dyn std::fmt::Debug>, from: Box<dyn std::fmt::Debug>) {
    to.n = 1;
    to.last = *from; //~ ERROR
}
fn text(to: &mut str, from: &str) {
    *to = *from; //~ ERROR
}
fn main() {}
