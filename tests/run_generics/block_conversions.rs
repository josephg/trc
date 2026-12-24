// What blocks behind `&` and the arms of `if`, `match` and `loop` are converted to, and what later arms know of the first.
use std::fmt::Debug;
use std::pin::Pin;
use std::rc::Rc;
trait T { fn f(&self) -> u8; }
impl T for u8 { fn f(&self) -> u8 { *self } }
struct W(Rc<dyn T>, u8);
struct P<X> { a: X, b: u8 }
#[inline(never)]
fn no() -> bool { false }
fn of(x: &Box<dyn T>) -> u8 { x.f() }
fn sized<X: ?Sized>(_: &X) -> usize { std::mem::size_of::<&X>() / std::mem::size_of::<usize>() }
fn main() {
    let b: &Box<dyn T> = &{ Box::new(1u8) };
    let g: &fn(u8) -> u8 = &{ |x: u8| x + 1 };
    let d: &&dyn Debug = &{ &7u8 };
    let s: &str = &{ String::from("abc") };
    let l: &[u8] = &{ vec![1, 2] };
    println!("{} {} {:?} {} {:?} {}", b.f(), g(1), d, s, l, of(&{ Box::new(5u8) }));
    println!("{} {}", sized::<[u8]>(&{ [1u8, 2] }), sized(&{ [1u8, 2] }));
    let pinned: Pin<Box<dyn T>> = Box::pin(1u8);
    let pinned = if no() { pinned } else { Box::pin(2u8) };
    let first: Rc<dyn T> = Rc::new(3u8);
    let shared = if no() { first } else { Rc::new(4u8) };
    let w = if no() { W(Rc::new(1), 2) } else { W(Rc::new(5), 6) };
    println!("{} {} {}", pinned.f(), shared.f(), w.0.f() + w.1);
    let a = match shared.f() { 1 => Some(1u8), 2 => Some(2), 4 => Some(3), _ => None };
    let p = if no() { P { a: 1u16, b: 1 } } else { P { a: 700, b: 9 } };
    let v = loop { if no() { break vec![1u8]; } break "ab".bytes().collect(); };
    let t = if no() { (1u8, 2i64) } else { (3, 4) };
    let n: String = if no() { String::new() } else { "5".parse().unwrap() };
    println!("{:?} {} {} {:?} {:?} {} {}", a, p.a, p.b, v, t, n, std::mem::size_of_val(&t));
}
