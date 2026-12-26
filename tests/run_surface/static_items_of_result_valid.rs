pub struct In(pub u8);
fn f<'a, 'b>(l: &'a [In], m: &'b [In]) -> impl Iterator<Item = &'a In> + 'a where 'b: 'a { let _ = l; m.iter() }
fn main() {}
