// lifetime
pub struct Cs<'a>(pub &'a u8); pub struct Rw<'a>(pub &'a u8); impl Cs<'_> { pub fn q(&mut self) -> Option<Rw<'_>> { Some(Rw(self.0)) } } pub struct Ow(pub u8); impl Ow { pub fn wd<'o, R>(&'o mut self, f: impl for<'q> FnOnce(&'q u8, &'o mut Cs<'q>) -> R) -> R { let _ = f; loop {} } }
impl Ow { pub fn we<R>(&mut self, f: impl for<'o, 'q> FnOnce(&'q u8, &'o mut Cs<'q>) -> R) -> R { let _ = f; loop {} } pub fn wf<R>(&mut self, f: impl for<'q> FnOnce(&'q mut Cs<'q>) -> Option<Rw<'q>>) { let _ = f; } }
fn n<'x, 'y>(o: &'x mut Ow, p: &'y u8) -> &'y u8 { let mut r = p; o.wd(|_c, s| r = s.0); r } //~ ERROR
fn main() {}
