// What is copied from behind an own `Deref` needs neither that value nor what it points to any more.
use std::{ops::Deref, rc::Rc};
struct Holder<'a, T>(&'a T);
impl<T> Deref for Holder<'_, T> {
    type Target = T;
    fn deref(&self) -> &T {
        self.0
    }
}
fn main() {
    let (x, y) = (1, 2);
    let mut o = Some(&x);
    let p = &mut o;
    let q = (*Holder(&p)).or(o);
    println!("{q:?}");
    let p = &mut o;
    let q = (*Rc::new(&p)).xor(o);
    println!("{q:?}");
    let mut t = (Some(&y), 1);
    let p = &mut t;
    let q = (*Holder(&p)).0.or(t.0);
    t.0 = None;
    println!("{q:?} {t:?}");
    let p = &mut o;
    let q = **Holder(&p);
    o = None;
    println!("{q:?} {o:?}");
}
