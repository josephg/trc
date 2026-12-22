#[repr(C)] struct C; #[repr(transparent)] struct A(u8, C);
fn main() {}
