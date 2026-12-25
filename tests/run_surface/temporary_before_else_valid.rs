pub struct Er(Vec<String>);
pub enum V<'a> { B(&'a str), N }
impl Er { pub fn it(&self) -> impl Iterator<Item = &String> + '_ { self.0.iter() } pub fn dy(&self) -> Box<dyn Iterator<Item = &String> + '_> { Box::new(self.0.iter()) } pub fn v(&self) -> std::slice::Iter<'_, String> { self.0.iter() } }
fn a(e: Er) -> Result<(), Er> { let Some(s) = e.it().find_map(|m| m.get(1..)) else { return Err(e) }; if s.len() > 1 { Ok(()) } else { Err(e) } }
fn b(e: Er) -> Result<(), Er> { let Some(s) = e.dy().find_map(|m| m.get(1..)) else { return Err(e) }; if s.len() > 1 { Ok(()) } else { Err(e) } }
fn c(e: Er) -> Result<(), Er> { let Some(s) = e.v().find_map(|m| m.get(1..)) else { return Err(e) }; if s.len() > 1 { Ok(()) } else { Err(e) } }
fn d(e: Er) -> Result<(), Er> { match Some(1) { Some(1) => { let Some(V::B(s)) = e.it().find_map(|m| Some(V::B(m))) else { return Err(e) }; if s.len() > 1 { Ok(()) } else { Err(e) } } _ => Ok(()) } }
fn f(e: Er) -> Result<(), Er> { let Some(s) = e.it().next() else { return Err(e) }; if s.len() > 1 { Err(e) } else { drop(s.len()); Ok(()) } }
fn h(r: Result<u8, Er>) -> Result<(), Er> { match r { Err(e) => { let Some(s) = e.it().next() else { return Err(e) }; if s.len() > 1 { Ok(()) } else { Err(e) } } _ => Ok(()) } }
fn i(r: Result<u8, Er>) -> Result<(), Er> { match r { Err(e) => { let Some(V::B(s)) = e.it().find_map(|m| Some(V::B(m))) else { return Err(e); }; if s.eq_ignore_ascii_case("a") { Ok(()) } else { let c = 1; Err(if c == 1 { e } else { Er(vec![]) }) } } _ => Ok(()) } }
fn main() {}
