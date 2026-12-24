// A reference as the argument for a `&Q` whose `Q` has bounds, in a generic body where it is thin or fat by instance, and its type is known only later.
use std::mem::{align_of_val, size_of_val};
trait L { fn n(&self) -> usize; }
impl L for u64 { fn n(&self) -> usize { *self as usize } }
impl L for str { fn n(&self) -> usize { self.len() } }
impl<T> L for [T] { fn n(&self) -> usize { self.len() } }
#[repr(C)] struct W<T: ?Sized> { a: u8, b: u32, t: T }
impl<T: ?Sized + L> L for W<T> { fn n(&self) -> usize { self.t.n() * 10 + self.a as usize } }
struct H<'a, T: ?Sized> { a: u8, r: &'a T, o: Option<&'a T> }
fn n1<T: L + ?Sized>(t: &T) -> usize { t.n() }
fn n2<T: L + ?Sized>(k: u8, t: &T, u: &T) -> (usize, usize, usize) { (t.n() + u.n(), size_of_val(t) + k as usize, align_of_val(u)) }
fn field<T: ?Sized + L>(t: &T) {
    let mut v = None;
    for i in 0..3 {
        match v { None => {} Some(a) => { let h = H { a: i, r: a, o: Some(a) }; println!("{} {:?} {:?}", n1(h.r), n2(h.a, h.r, h.r), n2(i, a, h.o.unwrap())); } }
        v = Some(t);
    }
}
fn closure<T: ?Sized + L>(t: &T) {
    let (mut v, mut n) = (None, 0);
    while n < 2 {
        if let Some((a, b)) = v { let c = |q: &T| q.n() + n1(a); let h = (b, 1u8); let d = || n2(h.1, h.0, a); println!("{} {:?}", c(a), d()); }
        v = Some((&*t, &*t)); n += 1;
    }
}
fn both<T: ?Sized + L>(t: &T) { field(t); closure(t); }
fn main() {
    both(&7u64); both("abc"); both(&[1u16, 2][..]);
    both(&W { a: 1, b: 2, t: 9u64 }); both(&W { a: 1, b: 2, t: [1u8, 3] } as &W<[u8]>);
    both(&W { a: 1, b: 2, t: W { a: 3, b: 4, t: [1u64, 2] } } as &W<W<[u64]>>);
}
