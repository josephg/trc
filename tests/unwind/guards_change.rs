// What a guard changes in a variable bound by value, through a `Cell` or the like, the arms after it see: the variable is in the matched value until the guard is true.
#![allow(irrefutable_let_patterns)]
use std::cell::{Cell, RefCell, OnceCell};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::sync::Mutex;
#[derive(Debug)] struct Big { c: Cell<u64>, more: [u64; 4] }
#[derive(Debug)] struct One(Cell<u32>);
// That there is a packed struct changes nothing for others.
#[repr(C, packed)] struct Packed(u8, u32, u8);
struct Loud(Cell<u32>);
impl Drop for Loud { fn drop(&mut self) { println!("drop {}", self.0.get()); } }
impl Big { fn hit(&self) -> bool { self.c.set(self.c.get() + 1); false } }
impl One { fn hit(&self) -> bool { self.0.set(self.0.get() + 1); false } }
impl Loud { fn hit(&self) -> bool { self.0.set(self.0.get() + 1); false } }
trait Hit { fn hit2(&self) -> bool; }
impl Hit for Big { fn hit2(&self) -> bool { self.hit() } }
impl Hit for One { fn hit2(&self) -> bool { self.hit() } }
impl Hit for Loud { fn hit2(&self) -> bool { self.hit() } }
fn big(n: u64) -> Result<u64, Big> { Err(Big { c: Cell::new(n), more: [n; 4] }) }
fn any<T: Hit, R>(x: Option<T>, end: impl Fn(T) -> R) -> Option<R> { match x { Some(e) if e.hit2() || e.hit2() => None, Some(e) if !e.hit2() => Some(end(e)), _ => None } }
enum Alt { A(Loud, u32), B(u32, Loud), C(One, One) }
fn alt(x: Alt) { match x { Alt::A(e, n) | Alt::B(n, e) if e.hit() || n > 7 => println!("first {n} {}", e.0.get()), Alt::A(e, n) | Alt::B(n, e) => println!("later {n} {}", e.0.get()), Alt::C(a, b) if a.hit() || b.hit() || b.hit() => println!("{a:?}"), Alt::C(a, b) => println!("{a:?} {b:?}") } }
fn both(x: (Loud, Loud)) { match x { (e, _) | (_, e) if e.hit() || e.0.get() > 10 => println!("either {}", e.0.get()), (a, b) => println!("both {} {}", a.0.get(), b.0.get()) } }
fn main() {
    println!("{}", size_of::<Packed>());
    match big(1) { Err(e) if e.hit() => {} Err(e) if e.hit() => {} Err(e) => println!("{e:?}"), Ok(_) => {} }
    let r = big(5); match r { Err(e) if e.hit() => {} Err(e) => println!("{e:?}"), Ok(_) => {} }
    match Some(One(Cell::new(1))) { Some(e) if e.hit() => {} Some(e) => println!("{e:?}"), None => {} }
    match One(Cell::new(1)) { e if e.hit() => {} e => println!("{e:?}") }
    match (Loud(Cell::new(1)), 5) { (e, 5) if e.hit() => {} (e, _) => println!("{}", e.0.get()) }
    match Some(Loud(Cell::new(1))) { Some(e) if e.hit() => {} _ => println!("other") }
    match Some(Loud(Cell::new(1))) { Some(e) if { e.hit(); true } => println!("in {}", e.0.get()), _ => {} }
    match Some(One(Cell::new(1))) { Some(e) if let false = e.hit() => println!("in {}", e.0.get()), _ => {} }
    match Some(One(Cell::new(1))) { Some(e @ One(_)) if [1, 2, 3].iter().any(|x| e.hit() || e.0.get() == *x + 1) => println!("in {}", e.0.get()), _ => {} }
    match [One(Cell::new(1)), One(Cell::new(2)), One(Cell::new(3))] { [a, rest @ ..] if a.hit() || rest[1].hit() => {} [first @ .., _] => println!("{first:?}") }
    println!("{:?} {:?} {:?}", any(Some(One(Cell::new(1))), |e| e.0.get()), any(big(1).err(), |e| e.c.get()), any(Some(Loud(Cell::new(1))), |e| e.0.get()));
    for n in [1, 8] { alt(Alt::A(Loud(Cell::new(n)), n)); alt(Alt::B(n, Loud(Cell::new(n)))); alt(Alt::C(One(Cell::new(n)), One(Cell::new(n)))); }
    for n in [1, 9, 10] { both((Loud(Cell::new(n)), Loud(Cell::new(n + 1)))); }
    // The guard replaces what is on the heap, and then panics: nothing is freed twice.
    let r = catch_unwind(|| match Some(RefCell::new(vec![1; 9])) { Some(l) if { *l.borrow_mut() = vec![2; 5]; l.borrow()[7] > 1 } => 1, _ => 2 });
    println!("{}", r.is_err());
    match Some(Mutex::new(String::from("a"))) { Some(m) if { m.lock().unwrap().push('b'); false } => {} Some(m) => println!("{}", m.into_inner().unwrap()), None => {} }
    match OnceCell::<Box<str>>::new() { c if c.get_or_init(|| "once".into()).len() > 4 => {} c => println!("{:?}", c.into_inner()) }
    let _ = catch_unwind(AssertUnwindSafe(|| match (Loud(Cell::new(30)), 1) { (e, 1) if { e.hit(); panic!("in the guard") } => drop(e), _ => {} }));
}
