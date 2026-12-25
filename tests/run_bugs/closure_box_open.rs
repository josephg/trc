// Closures that use or hold a `Box<T>` with `T: ?Sized`: by value they get the box, not only its pointer.
trait Say { fn say(&self) -> usize; fn poke(&mut self); }
impl Say for str { fn say(&self) -> usize { self.len() } fn poke(&mut self) { self.make_ascii_uppercase() } }
impl Say for [u8] { fn say(&self) -> usize { self.iter().map(|x| *x as usize).sum() } fn poke(&mut self) { self[0] += 1 } }
impl Say for u8 { fn say(&self) -> usize { *self as usize } fn poke(&mut self) { *self += 1 } }
struct D(u8); impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0) } } impl Say for D { fn say(&self) -> usize { self.0 as usize + 50 } fn poke(&mut self) { self.0 += 1 } }
fn a<T: ?Sized + Say>(b: Box<T>) -> impl Fn() -> usize { move || (&*b).say() }
fn a2<T: ?Sized + Say>(b: Box<T>) -> impl Fn() -> usize { move || b.say() }
fn a3<T: ?Sized + Say>(mut b: Box<T>) -> impl FnMut() -> usize { move || { b.poke(); b.say() } }
fn a4<T: ?Sized + Say>(mut b: Box<T>) -> impl FnMut() -> usize { move || { let x = &mut *b; x.poke(); x.say() } }
fn a5<T: ?Sized + Say>(b: (u8, Box<T>)) -> impl Fn() -> usize { move || { let x = &*b.1; x.say() + b.0 as usize } }
fn a6<T: ?Sized + Say>(b: Box<T>) -> usize { let f = || b.say(); let g = || { let x = &*b; x.say() }; f() + g() }
fn a7<T: ?Sized + Say>(mut b: Box<T>) -> usize { let mut f = || { b.poke(); }; f(); f(); b.say() }
fn a8<T: ?Sized + Say>(b: Box<T>) -> impl FnOnce() -> Box<T> { move || b }
fn a9<T: ?Sized + Say>(b: Box<T>) -> impl FnOnce() -> usize { || { let c = b; c.say() } }
fn a10<T: ?Sized + Say>(b: &Box<T>) -> usize { let f = || b.say(); let g = move || (**b).say(); f() + g() }
fn a11<'a, T: ?Sized + Say>(b: Box<&'a T>) -> impl Fn() -> usize + use<'a, T> { move || b.say() + (**b).say() }
struct Q<'a, T: ?Sized> { r: &'a T, l: [&'a T; 2] }
fn a12<'a, T: ?Sized + Say>(q: Q<'a, T>) -> impl Fn() -> usize + use<'a, T> { move || { let g = || q.l[1].say() * 2 + match q.r { x => x.say() }; g() } }
fn go<T: ?Sized + Say>(m: &dyn Fn() -> Box<T>) {
  println!("{} {} {} {}", a(m())(), a2(m())(), a3(m())(), a4(m())());
  println!("{} {} {} {} {} {} {}", a5((1, m()))(), a6(m()), a7(m()), a8(m())().say(), a9(m())(), a10(&m()), a11(Box::new(&*m()))());
  let b = m(); println!("{}", a12(Q { r: &*b, l: [&*b, &*b] })()); }
fn main() { go::<str>(&|| "abc".into()); go::<[u8]>(&|| vec![1u8, 2].into()); go::<u8>(&|| Box::new(7)); go::<D>(&|| Box::new(D(1))); }
