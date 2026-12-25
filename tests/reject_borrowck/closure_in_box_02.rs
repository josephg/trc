// E0373
pub fn boxed<F: for<'a> Fn(&'a u8) -> Box<dyn Fn(u8) -> u8 + 'a>>(_: F) {}
pub fn stat<F: for<'a> Fn(&'a u8) -> Box<dyn Fn(u8) -> u8>>(_: F) {}
pub fn any<R, F: Fn() -> R>(_: F) {}
pub fn anym<R, F: FnMut() -> R>(_: F) {}
fn d() { boxed(|_| { let z = 1; Box::new(|y| z + y) }); } //~ ERROR
fn main() {}
