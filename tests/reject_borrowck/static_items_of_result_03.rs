// lifetime
pub struct In(pub u8);
fn c<'a>(l: &'a [In]) -> std::slice::Iter<'static, In> { l.iter() } //~ ERROR
fn main() {}
