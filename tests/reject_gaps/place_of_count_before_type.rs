// The number of arguments is told before the type of one of them, at what is called.
struct S;
impl S {
    fn method(&self, _: u32, _: u8) {}
}
fn main() {
    S.method( //~ ERROR
        "a",
        2,
        3,
    );
}
