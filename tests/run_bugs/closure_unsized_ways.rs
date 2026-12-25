// What a closure captures of references to a type that may have no size: used, changed, nested, in parts, behind others, in futures.
use std::{rc::Rc, future::Future, pin::pin, task::{Context, Waker, Poll}};
type B<'a, T> = Box<dyn Fn() -> T + 'a>;
fn run<F: Future>(f: F) -> F::Output { let mut f = pin!(f); let mut c = Context::from_waker(Waker::noop()); loop { if let Poll::Ready(x) = f.as_mut().poll(&mut c) { return x; } } }
fn swap<'a, S: AsRef<str> + ?Sized>(mut s: &'a S, o: &'a S) -> String { let mut f = || { let r = s.as_ref().to_string(); s = o; r }; let a = f(); let b = f(); a + &b + s.as_ref() }
fn var<'a, S: AsRef<str> + ?Sized>(s: &'a S) -> String { let f = || { let r = &s; r.as_ref().len() }; format!("{}{}", f(), std::mem::size_of_val(&f)) }
fn nest<'a, S: AsRef<str> + ?Sized>(s: &'a S) -> B<'a, usize> { let f = || { let g = || s.as_ref().len(); g() + g() }; Box::new(f) }
fn strukt<'a, S: AsRef<str> + ?Sized>(s: (&'a S, String, &'a S)) -> usize { let f = || s.0.as_ref().len() * 10 + s.2.as_ref().len(); let n = f(); let t = s.1; t.len() + n + s.0.as_ref().len() }
fn behind<'a, S: AsRef<str> + ?Sized>(s: &'a (&'a S, u8)) -> B<'a, usize> { Box::new(|| s.0.as_ref().len() + s.1 as usize) }
fn behind2<'a, S: AsRef<str> + ?Sized>(s: &'a &'a S) -> B<'a, usize> { Box::new(|| s.as_ref().len()) }
fn arr<'a, S: AsRef<str> + ?Sized>(s: [&'a S; 2]) -> usize { let f = |i: usize| s[i].as_ref().len(); f(0) * 10 + f(1) }
fn opt<'a, S: AsRef<str> + ?Sized>(s: Option<&'a S>) -> usize { let f = || match s { Some(x) => x.as_ref().len(), None => 0 }; let g = || if let Some(x) = &s { x.as_ref().len() } else { 0 }; f() * 10 + g() }
fn rc<S: AsRef<str> + ?Sized>(s: Rc<S>, b: Box<S>) -> usize { let f = || (*s).as_ref().len() * 10 + (*b).as_ref().len(); f() + b.as_ref().as_ref().len() }
fn boxref<'a, S: AsRef<str> + ?Sized>(s: Box<&'a S>) -> usize { let f = || (*s).as_ref().len(); f() }
fn asy<'a, S: AsRef<str> + ?Sized>(s: &'a S) -> impl Future<Output = usize> + use<'a, S> { let f = async || s.as_ref().len(); async move { f().await + f().await } }
fn asy2<'a, S: AsRef<str> + ?Sized>(s: &'a S) -> usize { let x = async { s.as_ref().len() }; run(x) }
fn raw<S: AsRef<str> + ?Sized>(s: *const S) -> usize { let f = || unsafe { (*s).as_ref().len() }; f() }
fn copy<'a, S: AsRef<str> + ?Sized>(s: &'a S) -> usize { let f = || { let t = s; let u = t; u.as_ref().len() }; let g = || s; f() + g().as_ref().len() }
fn mutb<S: AsMut<[u8]> + ?Sized>(s: &mut S) -> u8 { { let mut f = || { let t = &mut *s; t.as_mut()[0] += 1; let mut g = || s.as_mut()[0] *= 2; g(); g(); }; f(); f(); } s.as_mut()[0] }
fn give<S: AsMut<[u8]> + ?Sized>(s: &mut S) -> u8 { fn eat<S: AsMut<[u8]> + ?Sized>(s: &mut S) { s.as_mut()[0] += 3; } let mut f = || eat(s); f(); f(); s.as_mut()[0] }
struct W<'a, S: ?Sized> { n: u8, s: &'a S, m: &'a mut u32 }
impl<'a, S: AsRef<str> + ?Sized> W<'a, S> { fn go(&mut self) -> usize { let mut f = |k| { *self.m += k; self.s.as_ref().len() + self.n as usize }; f(1) + f(2) } fn it(&self) -> impl Iterator<Item = u8> + '_ { (0..self.s.as_ref().len()).map(|i| self.s.as_ref().as_bytes()[i] + self.n) } }
struct T<S: ?Sized> { n: u8, s: S }
fn tl<S: AsMut<[u8]> + ?Sized>(t: &mut T<S>) -> u8 { { let mut f = || { t.n += 1; t.s.as_mut()[0] += t.n }; f(); f(); } t.n + t.s.as_mut()[0] }
fn all<S: AsRef<str> + ?Sized>(s: &S, o: &S, w: Box<S>) { let mut m = 0;
  println!("{} {} {} {} {} {}", swap(s, o), var(s), nest(s)(), strukt((s, "xyz".into(), o)), behind(&(s, 7))(), behind2(&s)());
  println!("{} {} {} {} {} {} {} {}", 0, arr([s, o]), opt(Some(s)), boxref(Box::new(s)), run(asy(s)), asy2(s), raw(s), copy(s));
  let mut x = W { n: 1, s, m: &mut m }; println!("{} {:?}", x.go(), x.it().collect::<Vec<_>>()); println!("{m} {}", rc(Rc::<Box<S>>::new(w).as_ref().as_ref().as_ref().to_string().into(), Box::new(String::from("q")))); }
fn main() { all("abc", "de", "zz".into()); all(&String::from("abc"), &String::from("de"), Box::new("zz".into())); println!("{} {}", rc::<str>("ab".into(), "c".into()), rc(Rc::new(String::from("ab")), Box::new(String::from("c"))));
  println!("{} {} {} {}", mutb(&mut [1u8, 2][..]), mutb(&mut vec![1u8]), give(&mut [1u8, 2][..]), give(&mut vec![1u8]));
  let t: &mut T<[u8]> = &mut T { n: 1, s: [1, 2, 3] }; println!("{} {}", tl(t), tl(&mut T { n: 1, s: vec![4u8] })); }
