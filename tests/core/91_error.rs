// `Error`, its objects, and what becomes a `Box<dyn Error>`.
use std::error::Error; use std::fmt; use std::sync::Arc;
#[derive(Debug)] struct Low(i32); impl fmt::Display for Low { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { write!(f, "low {}", self.0) } } impl Error for Low {}
#[derive(Debug)] struct High { by: Low } impl fmt::Display for High { fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("high") } } impl Error for High { fn source(&self) -> Option<&(dyn Error + 'static)> { Some(&self.by) } }
#[derive(Debug)] enum E { Parse(std::num::ParseIntError), Io(Box<dyn Error + Send + Sync>) } impl fmt::Display for E { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { match self { E::Parse(e) => write!(f, "parse: {e}"), E::Io(e) => write!(f, "io: {e}") } } }
impl Error for E { fn source(&self) -> Option<&(dyn Error + 'static)> { match self { E::Parse(e) => Some(e), E::Io(e) => Some(&**e) } } } impl From<std::num::ParseIntError> for E { fn from(e: std::num::ParseIntError) -> E { E::Parse(e) } }
fn p(s: &str) -> Result<i32, E> { let n: i32 = s.parse()?; if n < 0 { return Err(E::Io("negative".into())); } Ok(n) }
fn b(k: i32) -> Result<i32, Box<dyn Error>> { match k { 0 => Err("text")?, 1 => Err(String::from("string"))?, 2 => Err(High { by: Low(7) })?, 3 => { p("x")?; } 4 => return Err(Box::new(Low(4))), 5 => { let n: u8 = "300".parse()?; return Ok(n as i32); } 6 => { String::from_utf8(vec![0xff])?; } 7 => { p("-5")?; } 8 => { u8::try_from(300)?; } 9 => return Err(format!("made {k}").into()), _ => {} } Ok(k) }
fn chain(e: &dyn Error) -> String { let mut s = e.to_string(); let mut c = e.source(); while let Some(x) = c { s += " <- "; s += &x.to_string(); c = x.source(); } s }
struct Loud(&'static str); impl Drop for Loud { fn drop(&mut self) { println!("drop {}", self.0); } } impl fmt::Debug for Loud { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str(self.0) } } impl fmt::Display for Loud { fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result { f.write_str(self.0) } } impl Error for Loud {}
fn main() {
    for k in 0..11 { match b(k) { Ok(n) => println!("ok {n}"), Err(e) => println!("{k}: {} / {e:?}", chain(&*e)) } }
    let e: Box<dyn Error> = Box::new(Loud("a")); println!("{} {}", e.is::<Loud>(), e.is::<Low>()); println!("{:?}", e.downcast_ref::<Loud>()); let e = e.downcast::<Low>().unwrap_err(); let l: Box<Loud> = e.downcast().unwrap(); println!("{}", l.0); drop(l);
    let e: Box<dyn Error + Send + Sync> = Loud("b").into(); let mut e: Box<dyn Error + Send + Sync> = e; println!("{}", e.downcast_mut::<Loud>().is_some()); let f: Box<dyn Error> = e; println!("{f}"); drop(f);
    let e: Box<dyn Error + Send> = Box::new(Low(1)); println!("{:?}", e.downcast::<Low>().unwrap());
    let a: Arc<dyn Error> = Arc::new(High { by: Low(3) }); println!("{} {}", chain(&*a), chain(&a.clone()));
    let r: &dyn Error = &&Low(5); println!("{r} {:?} {}", r.source().is_none(), Error::source(&Box::new(High { by: Low(9) })).unwrap());
    #[allow(deprecated)] { println!("{} {}", Low(1).description(), High { by: Low(2) }.cause().unwrap()); }
    let q: Result<(), Box<dyn Error + Send + Sync>> = (|| { std::str::from_utf8(&[0xc0])?; Ok(()) })(); println!("{}", q.unwrap_err());
    let c: std::borrow::Cow<str> = "cow".into(); let e: Box<dyn Error> = c.into(); println!("{e}"); println!("{:?}", <[u8; 2]>::try_from(&[1u8][..]).map_err(|e| Box::<dyn Error>::from(e).to_string()));
    println!("{:?}", 'a'.to_digit(10).ok_or("no digit").map_err(Box::<dyn Error>::from)); fn is<T: Error>() {} is::<fmt::Error>(); is::<std::cell::BorrowError>(); is::<std::convert::Infallible>(); is::<std::alloc::LayoutError>(); is::<std::collections::TryReserveError>(); is::<std::char::ParseCharError>(); is::<std::str::ParseBoolError>(); is::<std::num::ParseFloatError>();
}
