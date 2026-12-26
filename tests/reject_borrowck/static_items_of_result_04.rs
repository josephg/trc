// lifetime
pub struct In(pub u8);
fn d<'a>(l: &'a [In], m: &'a Vec<In>) -> impl Iterator<Item = &'static In> + 'a { l.iter().chain(m) } //~ ERROR
fn main() {}
