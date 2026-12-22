// Auto traits of opaque types: those of the type behind, also through generic fns, closures and fields.
use std::cell::Cell;
trait Tr { fn n(&self) -> i32; }
impl Tr for i32 { fn n(&self) -> i32 { *self } }
struct C(Cell<i32>); impl Tr for C { fn n(&self) -> i32 { self.0.get() } }
impl<T: Tr> Tr for (T, T) { fn n(&self) -> i32 { self.0.n() + self.1.n() } }
struct W<T>(T);
trait Go { fn go(&self) -> i32; } impl<T: Send + Tr> Go for W<T> { fn go(&self) -> i32 { self.0.n() } }
fn send<T: Send>(t: T) -> T { t }
fn sync<T: Sync>(_: &T) -> i32 { 1 }
fn main() {
    let (a, c) = (send(plain()), send(cell()));
    assert!(a.n() + c.n() == 7 && sync(&a) == 1);
    assert!(send(pair(1, 2)).n() == 3 && through(5i32).n() == 10);
    let k = clos(4); let k = send(move || k() + 1);
    assert!(k() == 5 && send(marked()).n() == 9 && sync(&marked()) == 1);
    assert!(W(plain()).go() == 3 && W(cell()).go() == 4 && send(Some([cell()]))  .is_some());
    let s: i32 = send(outer()).n(); assert!(s == 3);
    assert!(open(true).n() == 3);
}
fn plain() -> impl Tr { 3 }
fn cell() -> impl Tr { C(Cell::new(4)) }
fn pair<T: Tr>(a: T, b: T) -> impl Tr { (a, b) }
fn through<T: Tr + Copy + Send>(t: T) -> impl Tr { let x = send(pair(t, t)); assert!(x.n() > 0); x }
fn clos(n: i32) -> impl Fn() -> i32 { move || n }
fn marked() -> impl Tr + Send + Sync { 9 }
fn outer() -> impl Tr { plain() }
fn open(b: bool) -> impl Tr + Send { let x = plain(); if b { return x; } plain() }
