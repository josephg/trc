// lifetime
pub struct In(pub u8);
fn h<'a>(l: &'a [In]) -> Box<dyn Iterator<Item = &'static In> + 'a> { Box::new(l.iter()) } //~ ERROR
fn main() {}
