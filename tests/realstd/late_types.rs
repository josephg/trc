// Auto traits of vectors and strings, whose capacity is a number with a pattern, and casts to `_` of trait objects.
use std::{collections::VecDeque, error::Error, io::Write, pin::Pin};
trait Sink { fn put(self: Pin<&mut Self>, b: &[u8]) -> usize; }
impl Sink for Vec<u8> { fn put(self: Pin<&mut Self>, b: &[u8]) -> usize { self.get_mut().extend_from_slice(b); b.len() } }
struct Entry { name: String, l: VecDeque<u8>, t: std::time::Duration }
fn unpin<T: Unpin>(_: &T) -> bool { true }
struct Out { w: Option<Box<dyn Write + Send>>, e: Option<Box<dyn Error + Send + Sync>> }
impl Out { fn to<W: Write + Send + 'static>(&mut self, w: Option<W>) -> &mut Self { self.w = w.map(|w| Box::new(w) as _); self } fn why(&self) -> Option<&(dyn Error + 'static)> { self.e.as_ref().map(|e| e.as_ref() as _) } }
fn main() {
    let mut v = vec![1u8]; println!("{}", Pin::new(&mut v).put(b"ab")); println!("{v:?}");
    let e = Entry { name: "x".into(), l: VecDeque::new(), t: std::time::Duration::from_secs(1) }; println!("{} {} {:?} {}", unpin(&e), e.name, e.t, e.l.len());
    let mut o = Out { w: None, e: Some("why".into()) }; o.to(Some(Vec::new())).w.as_mut().unwrap().write_all(b"a").unwrap(); println!("{}", o.why().unwrap());
}
