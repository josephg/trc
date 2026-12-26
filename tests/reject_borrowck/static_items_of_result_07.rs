// lifetime
pub struct In(pub u8);
fn i<'a>(l: &'a u8) -> impl Into<&'static u8> + 'a { l } //~ ERROR
fn main() {}
