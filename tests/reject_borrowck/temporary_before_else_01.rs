// E0505
pub struct Er(Vec<String>);
pub enum V<'a> { B(&'a str), N }
impl Er { pub fn it(&self) -> impl Iterator<Item = &String> + '_ { self.0.iter() } pub fn dy(&self) -> Box<dyn Iterator<Item = &String> + '_> { Box::new(self.0.iter()) } pub fn v(&self) -> std::slice::Iter<'_, String> { self.0.iter() } }
fn g(e: Er) -> Result<(), Er> { let Some(s) = e.it().next() else { return Err(e) }; drop(e); drop(s.len()); Ok(()) } //~ ERROR
fn main() {}
