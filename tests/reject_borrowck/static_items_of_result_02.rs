// lifetime
pub struct In(pub u8);
fn b<'a>(l: &'a [In]) -> impl Iterator<Item = &'static In> { l.iter() } //~ ERROR
fn main() {}
