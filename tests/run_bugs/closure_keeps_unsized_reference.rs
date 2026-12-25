// A closure that uses `s: &S` with `S: ?Sized` holds a copy of that reference, not one to the variable, which is gone when the closure is returned.
use std::{mem::size_of_val as size, ops::Index};
trait Pick: Index<usize> {
    fn count(&self) -> usize;
    fn pick(&self, n: usize) -> impl Iterator<Item = &Self::Output> { (0..n).map(|i| &self[i % self.count()]) }
}
impl<T> Pick for [T] { fn count(&self) -> usize { self.len() } }
impl<T, const N: usize> Pick for [T; N] { fn count(&self) -> usize { N } }
trait Name { fn name(&self) -> String; fn names(&self) -> impl Fn(usize) -> String { |n| self.name().repeat(n) } }
impl Name for str { fn name(&self) -> String { self.to_string() } }
impl Name for u8 { fn name(&self) -> String { format!("<{self}>") } }
impl<'a> Name for dyn Fn() -> u8 + 'a { fn name(&self) -> String { format!("[{}]", self()) } }
fn lens<'a, S: AsRef<[u8]> + ?Sized>(s: &'a S) -> impl Iterator<Item = usize> + use<'a, S> { (0..3).map(|i| s.as_ref().len() + i) }
fn field<'a, S: AsRef<[u8]> + ?Sized>(s: (u8, &'a S)) -> Box<dyn Fn() -> usize + 'a> { let f = || s.1.as_ref().len(); let g = f; Box::new(move || g() + s.0 as usize) }
struct Tail<S: ?Sized>(u8, S);
fn tail<'a, S: AsRef<[u8]> + ?Sized>(s: &'a Tail<S>) -> impl Fn() -> usize + use<'a, S> { || s.1.as_ref().len() + s.0 as usize }
fn change<'a, S: AsMut<[u8]> + ?Sized>(s: &'a mut S) -> impl FnMut(u8) + use<'a, S> { |x| for b in s.as_mut() { *b += x; } }
fn boxed<S: AsRef<[u8]> + ?Sized>(s: Box<S>) -> usize { let f = || s.as_ref().as_ref().len(); f() + f() }
fn twice<S: AsMut<[u8]> + ?Sized>(s: &mut S) -> usize { let mut f = || { s.as_mut()[0] += 1; s.as_mut().len() }; f() + f() + s.as_mut()[0] as usize }
fn sizes<S: ?Sized>(s: &S) -> [usize; 3] { [size(&|| size(s)), size(&|| { let _t = &*s; }), size(&move || size(s))] }
#[inline(never)]
fn clobber(n: usize) -> usize { let a = [n; 200]; std::hint::black_box(&a).iter().sum() }
fn main() {
    let v = [1, 2, 4, 8];
    let (a, b) = (v.pick(6), v[1..].pick(4));
    let (c, d) = ("ab".names(), 7u8.names());
    let k = 5u8; let h = move || k; let o: &dyn Fn() -> u8 = &h; let e = o.names();
    let (f, g) = (lens("abc"), lens(&[1u8, 2]));
    let (i, j) = (field((9, "abcd")), field((1, &[1u8, 2])));
    let t: &Tail<[u8]> = &Tail(3, [1u8, 2]); let (l, m) = (tail(t), tail(&Tail(1, [0u8; 7])));
    clobber(3);
    println!("{:?} {:?}", a.collect::<Vec<_>>(), b.collect::<Vec<_>>());
    println!("{} {} {}", c(2), d(3), e(2));
    println!("{:?} {:?} {} {} {} {}", f.collect::<Vec<_>>(), g.collect::<Vec<_>>(), i(), j(), l(), m());
    let mut w = [1u8, 2, 3];
    { let mut x = change(&mut w[1..]); clobber(4); x(5); x(1); }
    { let mut x = change(&mut w); clobber(4); x(1); }
    println!("{w:?} {} {}", twice(&mut w[..2]), twice(&mut w));
    println!("{} {}", boxed::<str>("abc".into()), boxed(Box::new([1u8; 9])));
    println!("{:?} {:?} {:?}", sizes("abc"), sizes(&1u8), sizes(o));
}
