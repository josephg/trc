pub struct Cs<'a>(pub &'a u8); pub struct Rw<'a>(pub &'a u8); impl Cs<'_> { pub fn q(&mut self) -> Option<Rw<'_>> { Some(Rw(self.0)) } } pub struct Ow(pub u8); impl Ow { pub fn wd<'o, R>(&'o mut self, f: impl for<'q> FnOnce(&'q u8, &'o mut Cs<'q>) -> R) -> R { let _ = f; loop {} } }
impl Ow { pub fn we<R>(&mut self, f: impl for<'o, 'q> FnOnce(&'q u8, &'o mut Cs<'q>) -> R) -> R { let _ = f; loop {} } pub fn wf<R>(&mut self, f: impl for<'q> FnOnce(&'q mut Cs<'q>) -> Option<Rw<'q>>) { let _ = f; } }
fn a(o: &mut Ow) -> Option<Rw<'_>> { o.wd(|_c, s| s.q()) }
fn c(o: &mut Ow) -> Option<Rw<'_>> { o.wd(|_c, s| { let r: Option<Rw<'_>> = s.q(); r }) }
fn d(o: &mut Ow) -> Option<Rw<'_>> { o.wd(|_c, s| -> Option<Rw<'_>> { s.q() }) }
fn e(o: &mut Ow) -> Option<Rw<'_>> { o.wd(|_c, s| -> Option<_> { s.q() }) }
fn h(x: &u8) -> &u8 { let f = |y: &'_ u8| -> &'_ u8 { let _ = y; x }; f(&1) }
fn j(x: &u8) -> &u8 { let f = |y| -> &'_ u8 { let _: &u8 = y; x }; f(x) }
fn main() {}
