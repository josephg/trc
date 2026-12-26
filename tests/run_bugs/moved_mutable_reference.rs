// flags: -A warnings
// A `move` closure or future that only reads through a `&mut T` takes the `&mut T`, which is `Send` if `T` is. It was taken
// for a `&T`, which is `Send` only if `T` is `Sync` (gluon).
use std::cell::Cell;
use std::future::Future;
use std::pin::pin;
use std::task::{Context, Waker};
fn send<T: Send>(t: T) -> T { t }
fn num(d: &Cell<u32>) -> u32 { d.get() }
struct S<'a> { a: u8, r: &'a mut Cell<u32>, t: (u8, &'a mut Cell<u32>) }
struct G<T> { r: T }
fn field(s: S) -> u32 { send(move || num(s.r))() }
fn deep(s: S) -> u32 { send(move || num(s.t.1))() }
fn gen<'a>(s: G<&'a mut Cell<u32>>) -> u32 { send(move || num(s.r))() }
fn boxed(s: Box<&mut Cell<u32>>) -> u32 { send(move || num(*s))() }
fn array(s: [&mut Cell<u32>; 2]) -> u32 { send(move || num(s[1]))() }
fn slice(s: &mut [Cell<u32>]) -> usize { fn n(s: &[Cell<u32>]) -> usize { s.len() } send(move || n(s))() }
fn dynamic(s: &mut (dyn Fn() -> u32 + Send)) -> u32 { fn n(s: &(dyn Fn() -> u32 + Send)) -> u32 { s() } send(move || n(s))() }
fn boxd(s: &mut Box<Cell<u32>>) -> u32 { send(move || num(s))() }
fn method(s: &mut Cell<u32>) -> u32 { send(move || s.get())() }
fn param<T: Send>(s: G<&mut T>, n: fn(&T) -> u32) -> u32 { send(move || n(s.r))() }
fn chosen(s: Result<u8, &mut Cell<u32>>) -> u32 { send(move || match s { Ok(n) => n as u32, Err(s) => num(s) })() }
async fn nop() {}
fn poll(f: impl Future<Output = u32> + Send) -> bool { pin!(f).poll(&mut Context::from_waker(Waker::noop())).is_ready() }
fn before(s: &mut Cell<u32>) -> bool { poll(async move { let n = num(s); nop().await; n }) }
fn behind(s: &mut Cell<u32>) -> bool { poll(async move { nop().await; num(s) }) }
fn both(s: S) -> bool { poll(async move { let n = num(s.r); nop().await; s.r.set(n + 1); num(s.t.1) }) }
fn main() {
    let c = Cell::new;
    println!("{}", field(S { a: 1, r: &mut c(2), t: (3, &mut c(4)) }));
    println!("{}", deep(S { a: 1, r: &mut c(2), t: (3, &mut c(4)) }));
    println!("{} {}", gen(G { r: &mut c(5) }), boxed(Box::new(&mut c(6))));
    println!("{} {}", array([&mut c(7), &mut c(8)]), slice(&mut [c(9)]));
    println!("{} {} {}", dynamic(&mut || 10), boxd(&mut Box::new(c(11))), method(&mut c(12)));
    println!("{} {}", param(G { r: &mut c(13) }, num), chosen(Err(&mut c(14))));
    println!("{} {}", before(&mut c(15)), behind(&mut c(16)));
    println!("{}", both(S { a: 1, r: &mut c(2), t: (3, &mut c(4)) }));
}
