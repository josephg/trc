// Such types behind Rc, Arc, cells, in structs, lists and results, and through several fns.
use std::any::Any;
use std::cell::{Cell, RefCell};
use std::fmt::{Debug, Display};
use std::ops::Deref;
use std::rc::{Rc, Weak};
use std::sync::{Arc, Mutex};

struct Noisy(&'static str);
impl Drop for Noisy { fn drop(&mut self) { println!("drop {}", self.0); } }
impl Debug for Noisy { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { write!(f, "Noisy {}", self.0) } }

fn counted() -> Rc<impl Debug + ?Sized> { let x: Rc<[Noisy]> = Rc::new([Noisy("a"), Noisy("b")]); x }
fn shared() -> Arc<impl Debug + Send + Sync + ?Sized> { let x: Arc<str> = "shared".into(); x }
fn object() -> Rc<impl Debug + ?Sized> { let x: Rc<dyn Debug> = Rc::new(Noisy("object")); x }
fn cell() -> Rc<RefCell<impl Debug + ?Sized>> { let x: Rc<RefCell<[u8]>> = Rc::new(RefCell::new([1, 2, 3])); x }
fn locked() -> Arc<Mutex<impl Debug + ?Sized>> { let x: Arc<Mutex<[u16]>> = Arc::new(Mutex::new([4, 5])); x }
fn through() -> Rc<impl Debug + ?Sized> { counted() }
fn twice() -> Rc<impl Debug + ?Sized> { through() }
fn option(some: bool) -> Option<Box<impl Debug + ?Sized>> { let x: Box<str> = "option".into(); some.then_some(x) }
fn result() -> Result<Box<impl Debug + ?Sized>, String> { let x: Box<[u32]> = vec![7, 8].into(); Ok(x) }
fn list() -> Vec<Box<impl Debug + ?Sized>> { let x: Vec<Box<str>> = vec!["one".into(), "three".into()]; x }
fn pair() -> (u8, Box<impl Debug + ?Sized>, u8) { let x: Box<str> = "pair".into(); (1, x, 2) }
fn lent<'a>(x: &'a [u8]) -> &'a (impl Debug + ?Sized) { x }
fn lent_twice<'a>(x: &'a [u8]) -> &'a (impl Debug + ?Sized) { lent(x) }
fn changed<'a>(x: &'a mut [u8]) -> &'a mut (impl Debug + AsMut<[u8]> + ?Sized) { x[0] = 9; x }
fn general<T: Debug + ?Sized>(x: &T) -> &(impl Debug + ?Sized + use<'_, T>) { x }

struct Holder<T: ?Sized> { before: u16, value: T }
struct Outer<'a, T: ?Sized> { name: &'static str, inner: &'a Holder<T>, own: Box<T> }
fn holder() -> Box<Holder<impl Debug + ?Sized>> { let x: Box<Holder<[Noisy]>> = Box::new(Holder { before: 3, value: [Noisy("held")] }); x }
fn owner() -> Holder<Box<impl Debug + ?Sized>> { let x: Box<dyn Debug> = Box::new(5u8); Holder { before: 4, value: x } }

trait Give { fn give(&self) -> Box<impl Debug + ?Sized>; fn kept(&self) -> &(impl Display + ?Sized) { "kept" } }
impl Give for u8 { fn give(&self) -> Box<impl Debug + ?Sized> { let x: Box<[u8]> = vec![*self; 2].into(); x } }
impl Give for str { fn give(&self) -> Box<impl Debug + ?Sized> { let x: Box<str> = self.into(); x } fn kept(&self) -> &(impl Display + ?Sized) { self } }
fn ask<T: Give + ?Sized>(x: &T) { let a = x.give(); println!("{:?} {:?} {}", a, &*a, std::mem::size_of_val(&*a)); println!("{}", x.kept()); }

struct Own<T: ?Sized>(Box<T>);
impl<T: ?Sized> Deref for Own<T> { type Target = T; fn deref(&self) -> &T { &self.0 } }
fn own() -> Own<impl Debug + ?Sized> { let x: Box<str> = "own".into(); Own(x) }

fn show<T: Debug + ?Sized>(what: &str, x: &T) { println!("{what} {:?} {} {}", x, std::mem::size_of_val(x), std::mem::align_of_val(x)); }

fn main() {
    let a = counted();
    show("rc", &*a);
    let b = a.clone();
    println!("{:?} {} {}", b, Rc::strong_count(&a), Rc::ptr_eq(&a, &b));
    let weak: Weak<_> = Rc::downgrade(&a);
    drop(a);
    println!("{:?}", weak.upgrade().is_some());
    drop(b);
    println!("{:?}", weak.upgrade().is_some());
    let s = shared();
    let t = { let s = s.clone(); move || { show("thread", &*s); } };
    if cfg!(target_family = "wasm") { t() } else { std::thread::spawn(t).join().unwrap() } // wasm has no threads
    show("arc", &*s);
    { let o = object(); show("object", &*o); let raw = Rc::into_raw(o); let back = unsafe { Rc::from_raw(raw) }; println!("{:?}", back); }
    let c = cell();
    show("cell", &*c.borrow());
    let m = locked();
    show("lock", &*m.lock().unwrap());
    let w = twice();
    show("twice", &*w);
    if let Some(x) = option(true) { show("option", &*x); }
    println!("{:?} {}", option(false), std::mem::size_of_val(&option(true)));
    match result() { Ok(x) => show("result", &*x), Err(e) => println!("{e}") }
    for x in &list() { show("list", &**x); }
    let l: Vec<_> = list().into_iter().rev().collect();
    println!("{:?} {:?}", l, l[0]);
    let (x, y, z) = pair();
    println!("{x} {:?} {z}", &*y);
    let mut bytes = [1u8, 2, 3];
    show("lent", lent(&bytes));
    show("lent twice", lent_twice(&bytes));
    { let r = changed(&mut bytes); r.as_mut()[1] = 8; show("changed", r); let r2 = &mut *r; r2.as_mut()[2] = 7; show("again", &*r2); }
    println!("{:?}", bytes);
    show("general", general("text"));
    show("general of general", general(general(&[1u64, 2][..])));
    let h = holder();
    println!("{} {}", h.before, std::mem::size_of_val(&*h));
    show("held", &h.value);
    let r = &h.value;
    let copy = r;
    show("copy", copy);
    drop(h);
    let o = owner();
    println!("{}", o.before);
    show("owner", &*o.value);
    ask(&3u8);
    ask("str");
    by_trait(&vec![1u8, 2]);
    by_trait(&3u8);
    let own = own();
    show("own", &*own);
    println!("{:?}", *own.0 .to_owned_text());
    let slot = Cell::new(Some(option(true).unwrap()));
    let taken = slot.take().unwrap();
    show("slot", &*taken);
    let mut two = [lent(&[1, 2]), lent(&[3])];
    two.swap(0, 1);
    println!("{:?}", two);
    let swapped = { let mut a = lent(&[1]); let mut b = lent(&[2, 2]); std::mem::swap(&mut a, &mut b); (a, b) };
    println!("{:?}", swapped);
    let chosen = if bytes[0] > 5 { lent(&bytes) } else { lent(&[]) };
    show("chosen", chosen);
    let f = |n: usize| list().swap_remove(n);
    show("closure", &*f(1));
    let outer = outer();
    println!("{}", outer);
    let _: Box<dyn Any> = Box::new(1u8);
}
trait Text { fn to_owned_text(&self) -> Box<String>; }
impl<T: Debug + ?Sized> Text for Box<T> { fn to_owned_text(&self) -> Box<String> { Box::new(format!("{:?}", &**self)) } }
fn outer() -> String {
    fn make<'a, T: ?Sized>(inner: &'a Holder<T>, own: Box<T>) -> Outer<'a, T> { Outer { name: "outer", inner, own } }
    let h: Box<Holder<[u8]>> = Box::new(Holder { before: 1, value: [1, 2] });
    let o = make(&h, Box::new([3, 4, 5]));
    format!("{} {} {:?} {:?}", o.name, o.inner.before, &o.inner.value, &*o.own)
}
trait Kept { fn kept(&self) -> &(impl Debug + ?Sized); fn boxed(&self) -> Box<impl Debug + ?Sized> { let x: Box<str> = "boxed".into(); x } }
impl Kept for Vec<u8> { fn kept(&self) -> &(impl Debug + ?Sized) { &self[..] } }
impl Kept for u8 { fn kept(&self) -> &(impl Debug + ?Sized) { self } fn boxed(&self) -> Box<impl Debug + ?Sized> { Box::new(*self) } }
#[allow(dead_code)]
fn by_trait<T: Kept + ?Sized>(x: &T) { let y = x.kept(); show("kept", y); let z = &*x.boxed(); show("boxed", z); }
