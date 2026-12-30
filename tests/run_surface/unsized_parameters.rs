// Parameters without a size: the caller gives the place, the callee drops what is there.
// Parameters without a size: the caller gives the place, the callee drops what is there.
#![feature(unsized_fn_params, forget_unsized)]
#![allow(internal_features)]
use std::fmt::Display;
struct D(&'static str); impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0) } } impl Display for D { fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result { f.write_str(self.0) } }
fn show(x: dyn Display, n: u8) { println!("{n} {}", &x) }
fn text(a: u64, x: str) -> usize { println!("{a} {}", &x); x.len() }
fn list<T: ?Sized + Count>(x: T) -> usize { x.count() }
fn show2(x: dyn Display, y: D) { println!("{} {}", &x, y); }
fn panics(x: dyn Display, _y: D) { println!("{}", &x); panic!() }
trait Count { fn count(&self) -> usize; fn take(self) -> usize; }
impl Count for [D] { fn count(&self) -> usize { self.len() } fn take(self) -> usize { self.len() * 10 } }
struct Tail<T: ?Sized>(u8, T);
fn tail(x: Tail<[u16]>) -> u16 { x.0 as u16 + x.1.iter().sum::<u16>() }
fn main() {
    println!("{}", std::panic::catch_unwind(|| panics(*(Box::new(D("in a panic")) as Box<dyn Display>), D("y"))).is_err());
    show2(*(Box::new(D("two")) as Box<dyn Display>), { println!("later"); D("z") });
    show(*(Box::new(D("shown")) as Box<dyn Display>), 3); println!("--");
    println!("{}", text(7, *Box::<str>::from("some text")));
    println!("{}", list(*(Box::new([D("a"), D("b")]) as Box<[D]>)));
    println!("{}", (*(Box::new([D("c")]) as Box<[D]>)).take());
    println!("{}", tail(*(Box::new(Tail(1, [2u16, 3])) as Box<Tail<[u16]>>)));
    std::mem::forget_unsized(*(Box::new([D("never")]) as Box<[D]>));
    std::mem::forget_unsized(*(Box::new(D("never")) as Box<dyn Display>)); std::mem::forget(D("no"));
}
