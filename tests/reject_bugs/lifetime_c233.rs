struct R<'a>(&'a u8);
fn f<F: Into<Option<R>>>(x: F) {} fn main() {}
