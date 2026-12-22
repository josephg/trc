// E0277
fn num(n: usize) { let _ = n; }
pub struct X([u8]); pub static Y: &'static X = { const Y: &'static [u8] = b""; &X(*Y) }; fn main() {}
