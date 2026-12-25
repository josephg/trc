pub fn boxed<F: for<'a> Fn(&'a u8) -> Box<dyn Fn(u8) -> u8 + 'a>>(_: F) {}
pub fn stat<F: for<'a> Fn(&'a u8) -> Box<dyn Fn(u8) -> u8>>(_: F) {}
pub fn any<R, F: Fn() -> R>(_: F) {}
pub fn anym<R, F: FnMut() -> R>(_: F) {}
fn a() { boxed(|x| Box::new(move |y| *x + y)); }
fn c() { boxed(|x| Box::new(|y| *x + y)); }
fn g() { let v = vec![1]; any(|| Box::new(|| v.len()) as Box<dyn Fn() -> usize>); }
fn main() {}
