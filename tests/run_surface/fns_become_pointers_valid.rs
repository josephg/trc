struct Mm<'a, T>(&'a mut T); impl<'a, T> Mm<'a, T> { fn rb(&mut self) -> Mm<'_, T> { Mm(self.0) } fn mk(x: &'a mut T) -> Self { Mm(x) } } fn f1<T>(a: Mm<'_, T>, b: Mm<'_, T>, l: bool) -> Result<u8, u8> { Ok(1) } fn f2<T>(a: Mm<'_, T>, b: Mm<'_, T>, l: bool) -> Result<u8, u8> { Ok(1) } fn id1<'a>(x: &'a u8) -> &'a u8 { x } fn id2<'a>(x: &'a u8) -> &'a u8 { x }
fn a() { for f in [f1::<u8>, f2::<u8>] { for l in [true, false] { let mut a = 1; let mut b = 2; let mut a = Mm::mk(&mut a); let mut b = Mm::mk(&mut b); f(a.rb(), b.rb(), l).unwrap(); } } }
fn b() { for f in [f1::<u8>, f2] { for l in [true, false] { let mut a = 1; let mut b = 2; f(Mm(&mut a), Mm(&mut b), l).unwrap(); } } }
fn c() { let l = [id1, id2]; for i in 0..2 { let a = 1; l[i](&a); } }
fn d() { let f = if true { id1 } else { id2 }; for i in 0..2 { let a = 1; f(&a); } }
fn f() { type T = u8; for n in 0..=64 { for f in [f1::<T>, f2::<T>] { let mut a = 1; let mut b = 2; f(Mm(&mut a), Mm(&mut b), true).unwrap(); } } }
fn g() { let l = vec![id1, id2]; for f in l { let a = 1; f(&a); } }
fn h() { let l = [id1 as fn(&u8) -> &u8, id2]; for f in l.iter() { let a = 1; f(&a); } }
fn i() { fn x<'a, T>(a: &'a T, b: &T) -> &'a T { a } fn y<'a, T>(a: &'a T, b: &T) -> &'a T { a } for f in [x::<u8>, y::<u8>] { let a = 1; let r = { let b = 2; f(&a, &b) }; drop(r); } }
fn main() {}
