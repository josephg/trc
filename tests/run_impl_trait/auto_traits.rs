// Auto traits of what is behind `impl Trait`, asked before the fns that say it are read, and by impls.
trait Tr { fn n(&self) -> i32; }
impl Tr for i32 { fn n(&self) -> i32 { *self } }
impl<T: Tr> Tr for (T, T) { fn n(&self) -> i32 { self.0.n() + self.1.n() } }
struct W<T>(T);
trait Go { fn go(&self) -> i32; }
impl<T: Send + Tr> Go for W<T> { fn go(&self) -> i32 { self.0.n() } }
fn send<T: Send>(t: T) -> T { t }
fn sync<T: Sync>(_: &T) -> i32 { 1 }
fn main() {
    let a = send(plain());
    println!("{} {}", a.n(), sync(&a));
    println!("{}", W(plain()).go());
    println!("{}", send(Some([plain()])).is_some());
    println!("{} {}", send(marked()).n(), sync(&marked()));
    println!("{} {}", send(outer()).n(), open(true).n());
    println!("{}", through(5i32).n());
    let k = closure(4);
    println!("{}", send(move || k() + 1)());
}
fn plain() -> impl Tr { 3 }
fn marked() -> impl Tr + Send + Sync { 9 }
fn outer() -> impl Tr { plain() }
fn open(b: bool) -> impl Tr + Send { let x = plain(); if b { return x; } plain() }
fn through<T: Tr + Copy + Send>(t: T) -> impl Tr { let x = send(pair(t, t)); assert!(x.n() > 0); x }
fn pair<T: Tr>(a: T, b: T) -> impl Tr { (a, b) }
fn closure(n: i32) -> impl Fn() -> i32 { move || n }
