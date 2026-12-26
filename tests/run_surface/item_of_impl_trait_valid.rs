use std::error::Error; pub struct F(pub Box<dyn Error>); pub struct H<'a, 'b, T>(&'a T, &'b str);
pub fn all(l: &[F]) -> impl Iterator<Item = &(dyn Error + 'static)> + '_ { l.iter().map(|f| &*f.0 as _) }
pub fn hunks<'a, 'b, T>(t: &'a [T], s: &'b str) -> impl Iterator<Item = H<'a, 'b, T>> + use<'a, 'b, T> { t.iter().map(move |t| H(t, s)) }
pub fn pairs<'a, 'b>(t: &'a [u8], s: &'b str) -> impl Fn(usize) -> (&'a u8, &'b str) { move |i| (&t[i], s) }
fn a(l: &[F]) -> Option<&(dyn Error + 'static)> { all(l).next() }
fn c<'a>(t: &'a [u8]) -> &'a u8 { let s = String::new(); let r = hunks(t, &s).next().unwrap().0; r } //~ E0515
fn d<'a, 'b>(t: &'a [u8], s: &'b str) -> &'b str { let r = hunks(t, s).next().unwrap().1; r }
fn f<'a, 'b>(t: &'a [u8], s: &'b str) -> &'b str { pairs(t, s)(1).1 }
fn h(e: &F) -> Option<&std::fmt::Error> { let l = std::slice::from_ref(e); all(l).next().and_then(|e| e.downcast_ref()) }
fn main() {}
