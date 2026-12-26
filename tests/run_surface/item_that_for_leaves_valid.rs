pub struct Xi<'a, F: FnMut(u8) -> bool>(&'a mut u8, F); pub struct Gd<'a>(&'a u8); impl Drop for Gd<'_> { fn drop(&mut self) {} } impl<F: FnMut(u8) -> bool> Drop for Xi<'_, F> { fn drop(&mut self) {} } impl<'a, F: FnMut(u8) -> bool> Iterator for Xi<'a, F> { type Item = Gd<'a>; fn next(&mut self) -> Option<Gd<'a>> { None } } pub struct Xj<'a>(&'a mut u8); impl Drop for Xj<'_> { fn drop(&mut self) {} } impl<'a> Iterator for Xj<'a> { type Item = Gd<'a>; fn next(&mut self) -> Option<Gd<'a>> { None } } impl<'a> Iterator for Xk<'a> { type Item = u8; fn next(&mut self) -> Option<u8> { None } } pub struct Xk<'a>(&'a mut u8); impl Drop for Xk<'_> { fn drop(&mut self) {} } pub struct T<'t>(&'t u8, u8); impl T<'_> { fn xi<F: FnMut(u8) -> bool>(&mut self, f: F) -> Result<Xi<'_, F>, String> { Ok(Xi(&mut self.1, f)) } fn xj(&mut self) -> Result<Xj<'_>, String> { Ok(Xj(&mut self.1)) } fn xk(&mut self) -> Result<Xk<'_>, String> { Ok(Xk(&mut self.1)) } fn xl(&mut self) -> Xk<'_> { Xk(&mut self.1) } }
fn a(w: &u8) { let mut t = T(w, 1); for _ in t.xi(|_| true).unwrap() {} for _ in t.xi(|_| true).unwrap() {} }
fn b(w: &u8) { let mut t = T(w, 1); for _ in t.xj().unwrap() {} for _ in t.xj().unwrap() {} }
fn c(w: &u8) { let mut t = T(w, 1); for _ in t.xk().unwrap() {} for _ in t.xk().unwrap() {} }
fn d(w: &u8) { let mut t = T(w, 1); for _ in t.xl() {} for _ in t.xl() {} }
fn e(w: &u8) { let mut t = T(w, 1); for _x in t.xl() {} t.xl(); }
fn f(w: &u8) { let mut t = T(w, 1); { let mut i = t.xl(); while let Some(_) = i.next() {} } t.xl(); }
fn g(w: &u8) { let mut t = T(w, 1); for x in t.xj().unwrap() { drop(x); } t.xl(); }
fn j(w: &u8) { let mut t = T(w, 1); for _ in t.xj().unwrap() { if *w == 1 { continue; } if *w == 2 { break; } } t.xl(); }
fn l(w: &mut Vec<Vec<String>>) -> usize { let mut n = 0; for ref x in w.drain(..) { for ref y in x.iter() { n += y.len(); } } w.clear(); n }
fn m(w: &mut Vec<(String, String)>) -> usize { let mut o = vec![]; let mut n = 0; for (ref a, b) in w.drain(..) { o.push(b); n += a.len(); } w.clear(); n + o.len() }
fn main() {}
