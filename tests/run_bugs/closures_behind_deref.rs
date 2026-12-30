// A closure behind a type that derefs to it, or behind an index, is called by what its captures say.
use std::ops::{Deref, DerefMut};
struct F2<F>(Box<F>); impl<F> Deref for F2<F> { type Target = F; fn deref(&self) -> &F { println!("shared"); &self.0 } } impl<F> DerefMut for F2<F> { fn deref_mut(&mut self) -> &mut F { println!("mut"); &mut self.0 } }
fn main() {
    let mut n = 0; let mut g = F2(Box::new(|x: i32| { n += x; n })); g(3); println!("{}", g(4));
    let k = 3; let f = F2(Box::new(|x: i32| x + k)); println!("{}", f(1));
    let mut m = 0; let mut h = F2(Box::new(|x: i32| { m += x; m })); let mut twice = || { h(1); h(2) }; println!("{} {}", twice(), twice());
    let mut p = 0; let mut v = vec![|x: i32| { p += x; p }]; v[0](1); println!("{}", v[0](5));
    let mut q = 0; let mut w = F2(Box::new(F2(Box::new(|x: i32| { q += x; q })))); w(1); println!("{}", w(5));
}
