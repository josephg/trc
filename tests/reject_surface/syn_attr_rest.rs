struct S {}
fn main() { let S { #[cfg(false)] .. } = S {}; }
