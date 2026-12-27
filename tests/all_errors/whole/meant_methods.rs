// What was meant by a method that is not there.
use std::cell::RefCell;
use std::sync::{Mutex, RwLock};

struct Holder { list: Vec<u8>, inner: Inner, run: fn(u8) -> u8 }
struct Inner { text: String }
fn fields(holder: Holder) {
    holder.push(1);
    holder.len();
    holder.run(1);
}

fn wrapped(a: RefCell<Vec<u8>>, b: Mutex<Vec<u8>>, c: RwLock<Vec<u8>>) -> Option<u8> {
    a.push(1);
    b.push(1);
    c.first();
    c.push(1);
    let list: Option<Vec<u8>> = None;
    list.first();
    let text: Result<String, u8> = Err(1);
    text.trim();
    None
}

struct Maker;
impl Maker {
    fn new() -> Maker { Maker }
    fn perhaps(_: u8) -> Option<Maker> { None }
    fn fixed() {}
    fn with(_: &Maker, _: u8) {}
}
trait Fixed { fn make(); }
impl Fixed for u8 { fn make() {} }
fn functions(maker: Maker) {
    Maker::build();
    maker.fixed();
    maker.with(1);
    1u8.make();
}

struct Of<T>(T);
impl Of<u8> { fn go(&self) {} }
impl Of<u16> { fn go(&self) {} }
impl Of<u32> { fn go(&self) {} }
fn others(of: Of<String>, list: Vec<u8>, text: String) {
    of.go();
    list.size();
    list.push_back(1);
    list.iter().enumerate().sort();
    text.iter();
}

fn numbers() {
    let x = 2.0;
    x.powi(2);
    1.pow(2);
    let y: _ = 1;
    y.pow(1);
}

struct Pointed;
impl Pointed { fn pointed(&self) {} }
struct Uncloned;
fn pointers(p: *const Pointed, u: &Uncloned) {
    p.pointed();
    let _: Uncloned = u.clone();
}

trait Boxed { fn boxed(self: Box<Self>); }
impl Boxed for u8 { fn boxed(self: Box<Self>) {} }
fn boxes() {
    1u8.boxed();
}

// How a value is made: the constructor of a tuple struct of the library is no associated function.
struct Built(u8);
impl Built { fn build() -> Self { Built(1) } }
fn makers() {
    let _stream = std::net::TcpStream::new();
    let _built = Built::new();
}

fn main() {}
