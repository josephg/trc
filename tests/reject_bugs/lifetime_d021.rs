struct R<'a>(&'a u8);
fn f() { let x: Option<fn() -> R> = None; } fn main() {}
