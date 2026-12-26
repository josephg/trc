// lifetime
pub struct In(pub u8);
fn a<'a>(l: &'a [In]) -> impl Iterator<Item = &'static In> + 'a { l.iter() } //~ ERROR
fn main() {}
