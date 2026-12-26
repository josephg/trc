// lifetime
pub struct In(pub u8);
fn e<'a>(l: &'a [In], m: &'a Vec<In>) -> impl Iterator<Item = &'static In> { l.iter().chain(m.iter()) } //~ ERROR
fn main() {}
