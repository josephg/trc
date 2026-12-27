// A reference that a closure or a future has captured and hands on as a raw pointer is captured as a reference: with
// it they are `Send`, and a `*const` leaves them `Fn`.
use std::cell::Cell;
use std::future::Future;
use std::pin::pin;
use std::task::{Context, Poll, Waker};
fn send<T: Send>(t: T) -> T { t }
// There are no threads on wasm.
fn in_thread<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    if cfg!(target_family = "wasm") { f() } else { std::thread::spawn(f).join().unwrap() }
}
fn shared<F: Fn() -> u8>(f: F) -> F { f }
unsafe fn read(p: *const u8) -> u8 { unsafe { *p } }
unsafe fn write(p: *mut u8, v: u8) { unsafe { *p = v } }
unsafe fn first(p: *const [u8]) -> u8 { unsafe { (&*p)[0] } }
unsafe fn cell(p: *const Cell<u8>) -> u8 { unsafe { (*p).get() } }
struct Pair<'a> { a: &'a u8, b: (u8, &'a mut u8) }
async fn wait() {}
async fn waits(s: &mut u8, all: &[u8]) -> u8 {
    let n = unsafe { first(all) };
    unsafe { write(s, n) };
    wait().await;
    unsafe { write(s, read(s) + 1) };
    wait().await;
    unsafe { std::ptr::read(s) }
}
fn run<T>(f: impl Future<Output = T> + Send) -> T {
    let mut f = pin!(f);
    loop {
        if let Poll::Ready(r) = f.as_mut().poll(&mut Context::from_waker(Waker::noop())) {
            return r;
        }
    }
}
fn leak<T>(x: T) -> &'static mut T { Box::leak(Box::new(x)) }
fn main() {
    static ONE: u8 = 1;
    let one = &ONE;
    let mut x = 5;
    let s = &mut x;
    println!("{} {}", send(move || unsafe { read(one) })(), shared(send(|| unsafe { read(s) }))());
    let mut write_it = send(|| unsafe { write(s, 6) });
    write_it();
    println!("{s}");
    let (t, c, l) = (leak(7), leak(Cell::new(8)), leak([9u8, 1]));
    let all = in_thread(move || unsafe {
        write(t, 10);
        *t += read(t);
        (*t, cell(c), first(l))
    });
    println!("{all:?}");
    let p = Pair { a: one, b: (3, leak(4)) };
    let mut parts = send(move || unsafe {
        write(p.b.1, read(p.a) + 11);
        *p.b.1 + p.b.0
    });
    moved();
    println!("{} {}", parts(), run(waits(&mut 1, &[20, 2])));
    println!("{}", run(async move { unsafe { read(one) + { wait().await; read(one) } } }));
}
/// A `&mut` that is moved and only lent as a `&` stays one: its type does not follow from how it is used.
fn moved() {
    fn get(c: &Cell<u8>) -> u8 { c.get() }
    let c = leak(Cell::new(8u8));
    let d = leak(Cell::new(9u8));
    let f = send(move || { let r: &Cell<u8> = d; get(c) + r.get() });
    let outer = send(move || { let inner = send(move || f() + 1); inner() });
    println!("{}", outer());
}
