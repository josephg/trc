// What the library may use and what a program names without a feature: macros of the library that use unstable items, stable traits in modules of unstable ones, a method of our own that the library has too, but unstable.
use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{self, ErrorKind};
use std::mem::*;
use std::ops::{ControlFlow, RangeInclusive};

thread_local! { static N: Cell<u32> = const { Cell::new(3) }; static L: RefCell<Vec<u32>> = RefCell::new(vec![1, 2]); }

trait Intersperse: Iterator + Sized { fn intersperse(self, x: Self::Item) -> Vec<Self::Item>; }
impl<I: Iterator> Intersperse for I where I::Item: Clone {
    fn intersperse(self, x: I::Item) -> Vec<I::Item> { let mut v = vec![]; for y in self { if !v.is_empty() { v.push(x.clone()); } v.push(y); } v }
}
trait Own { fn is_none_or_zero(&self) -> bool; }
impl Own for Option<u32> { fn is_none_or_zero(&self) -> bool { self.map_or(true, |x| x == 0) } }

// The library has constants of these names, which need a feature.
trait Bits: Sized { const SIGN_MASK: u32; const HALF: Self; fn sign() -> u32 { Self::SIGN_MASK } }
impl Bits for f32 { const SIGN_MASK: u32 = 7; const HALF: f32 = f32::from_bits(f32::SIGN_MASK) * 0.0 + 0.5; }

fn parse(s: &str) -> Result<u32, Box<dyn std::error::Error>> { let n: u32 = s.parse()?; if n > 9 { return Err(Box::new(io::Error::new(ErrorKind::InvalidInput, "large"))); } Ok(n) }
const LEN: usize = size_of::<u64>() + "abc".len() + u8::MAX.count_ones() as usize;
const BIG: u32 = match u32::from_str_radix("77", 8) { Ok(n) => n.wrapping_add(1), Err(_) => 0 };

async fn later() -> u32 { std::future::ready(4).await }

fn main() {
    let v: Vec<u32> = (1..4).collect();
    println!("{:?}", v.iter().copied().intersperse(0));
    println!("{} {}", Some(0).is_none_or_zero(), LEN);
    println!("{:?} {}", parse("12").map_err(|e| e.to_string()), parse("7").unwrap());
    N.with(|n| n.set(n.get() + 1));
    L.with_borrow_mut(|l| l.push(3));
    println!("{} {:?} {BIG}", N.get(), L.take());
    let mut s = String::new();
    write!(s, "{}", format_args!("{}", 1)).unwrap();
    assert_eq!(s, "1");
    let r = v.iter().try_for_each(|x| if *x == 2 { ControlFlow::Break(*x) } else { ControlFlow::Continue(()) });
    println!("{r:?} {}", RangeInclusive::new(1, 3).contains(&3));
    let mut m: HashMap<&str, u32> = HashMap::new();
    *m.entry("a").or_default() += 1;
    println!("{:?} {}", m, replace(&mut 5, 6));
    println!("{} {} {}", f32::SIGN_MASK, <f32 as Bits>::sign(), f32::HALF);
    let mut f = std::pin::pin!(later());
    let mut cx = std::task::Context::from_waker(std::task::Waker::noop());
    println!("{:?}", f.as_mut().poll(&mut cx));
    println!("{}", unsafe { std::intrinsics::transmute::<u32, i32>(7) });
}
use std::future::Future;
