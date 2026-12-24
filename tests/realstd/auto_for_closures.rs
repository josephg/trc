// Impls of auto traits that ask what a closure takes and returns, for closures of the very fn that needs them.
use std::marker::PhantomPinned;
use std::pin::Pin;

struct Again<F> { f: F, p: PhantomPinned }
impl<A, F: FnMut() -> A> Unpin for Again<F> {}
fn again<F>(f: F) -> Again<F> { Again { f, p: PhantomPinned } }

trait Source { type Item; fn next(self: Pin<&mut Self>) -> Option<Self::Item>; }
impl<A, F: FnMut() -> A> Source for Again<F> {
    type Item = A;
    fn next(mut self: Pin<&mut Self>) -> Option<A> { let _ = &self.p; Some((&mut self.f)()) }
}

// What the bound says is what the closure returns.
struct Byte<F>(F, #[allow(dead_code)] PhantomPinned);
impl<F: Fn() -> u8> Unpin for Byte<F> {}

struct Pair<T>(T, u8);
fn moves<T: Unpin>(t: T) -> T { t }

fn generic<A, F: FnMut() -> A>(f: F) -> (Option<A>, Option<A>) {
    let mut s = again(f);
    (Pin::new(&mut s).next(), Pin::new(&mut s).next())
}

fn main() {
    let mut n = 0;
    let mut s = again(|| { n += 1; n });
    Pin::new(&mut s).next();
    println!("{:?}", Pin::new(&mut s).next());
    println!("{:?}", Pin::new(&mut again(|| 'x')).next());
    println!("{:?}", generic(|| "y"));
    let b = moves(Byte(|| 200, PhantomPinned));
    println!("{}", std::mem::size_of_val(&(b.0)()));
    let mut p = moves(Pair(again(|| { n += 5; n }), 1));
    println!("{} {} {}", (p.0.f)(), (p.0.f)(), p.1);
    let mut o = moves(Some(again(|| again(|| 'c'))));
    println!("{}", (o.as_mut().map(|o| (o.f)()).unwrap().f)());
}
