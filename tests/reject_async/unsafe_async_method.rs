struct S; impl S { #[cfg(any())] unsafe async fn g() {} }
fn main() {}
