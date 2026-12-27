// Pointers and references to an opaque type that may have no size keep its length or vtable.
use std::fmt::{Debug, Display};
fn list(n: usize) -> Box<impl Debug + ?Sized> { let x: Box<[usize]> = (0..n).collect(); x }
fn object() -> Box<impl Display + ?Sized> { let x: Box<dyn Display> = Box::new(5u8); x }
fn lent<'a>(x: &'a str) -> &'a (impl Debug + ?Sized) { x }
fn sized() -> Box<impl Debug + ?Sized> { Box::new(7u16) }
fn deep(n: u32) -> Box<impl Debug + ?Sized> { if n > 0 { let inner = deep(n - 1); println!("{:?}", inner); } let x: Box<str> = "deep".into(); x }
struct Holder<T: ?Sized> { n: u8, value: T }
fn held() -> Box<Holder<impl Debug + ?Sized>> { let x: Box<Holder<[u8]>> = Box::new(Holder { n: 1, value: [1, 2, 3] }); x }
fn main() {
    let l = list(3);
    let r = &*l;
    println!("{:?} {}", r, std::mem::size_of_val(r));
    let o = object();
    let p: &_ = &*o;
    println!("{} {}", p, std::mem::size_of_val(&p));
    println!("{:?}", lent("abc"));
    let s = sized();
    println!("{:?} {}", &*s, std::mem::size_of_val(&s));
    deep(1);
    let h = held();
    println!("{} {:?} {}", h.n, &h.value, std::mem::size_of_val(&*h));
    let v = vec![&*l, r];
    println!("{:?}", v);
    let c = move || format!("{:?}", &*l);
    println!("{}", c());
}
