// E0277
#[repr(packed)] struct P<T: ?Sized> { a: u8, t: T }
fn main() {}
