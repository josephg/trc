// lifetime
pub struct In(pub u8); pub struct Mo { pub a: Vec<In>, pub b: Vec<In>, pub c: Option<In> } pub const fn is<'s, T: Iterator<Item = (&'s str, u8)>>(v: T) -> T { v }
fn d<'a, 'b>(m: &'a Mo, n: &'b Mo) -> impl Iterator<Item = &'a In> { m.a.iter().chain(&m.b).chain(&m.c).chain(&m.b).chain(&m.c).chain(&m.b).chain(&m.c).chain(&m.b).chain(&m.c).chain(&n.b).chain(&m.c) } //~ ERROR
fn main() {}
