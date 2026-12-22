// E0321
struct Foo;
unsafe impl Send for &'static Foo {}
fn main() {}
