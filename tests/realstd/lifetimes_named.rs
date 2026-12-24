use std::future::Future;
struct Ref<'a>(&'a u8);
trait Lend { type Item<'a> where Self: 'a; fn lend<'a>(&'a mut self) -> Self::Item<'a>; }
impl Lend for u8 { type Item<'a> = &'a u8; fn lend<'a>(&'a mut self) -> &'a u8 { *self += 1; self } }
fn lends<L>(mut l: L) -> u8 where L: for<'a> Lend<Item<'a> = &'a u8> { *l.lend() }
trait Get<'a> { type Out; }
impl<'a> Get<'a> for u8 { type Out = &'a u8; }
trait Tr { const N: u8; fn f<'a>(&self, x: &'a u8) -> &'a u8; fn g<'a, 'b: 'a>(x: &'a u8, y: &'b u8) -> &'a u8; fn h<'a>(x: &'a u8) -> &'a u8 where 'a: 'a; fn e(&self, x: &u8) -> u8; }
struct A;
impl Tr for A {
    const N: u8 = 1;
    fn f<'x>(&self, x: &'x u8) -> &'x u8 { x }
    fn g<'p, 'q: 'p>(x: &'p u8, y: &'q u8) -> &'p u8 { if *x > 1 { x } else { y } }
    fn h<'c: 'c>(x: &'c u8) -> &'c u8 { x }
    fn e<'z>(&self, x: &'z u8) -> u8 { *x }
}
fn a(f: for<'a> fn(&'a u8) -> &'a u8) -> u8 { *f(&1) }
fn b<F>(f: F) -> u8 where F: for<'a> Fn(&'a u8, Ref<'a>) -> &'a u8 { *f(&2, Ref(&2)) }
fn c<F>(f: F) -> u8 where for<'a> F: Fn(Ref<'a>) -> Ref<'a> { *f(Ref(&3)).0 }
fn d<T>(t: T) -> usize where for<'a> &'a T: IntoIterator<Item = &'a u8> { (&t).into_iter().count() }
fn e<F>(f: F) -> u8 where F: for<'a> Fn(&'a u8) -> <u8 as Get<'a>>::Out { *f(&5) }
fn g(f: &dyn for<'a> Fn(&'a u8) -> Box<dyn Fn(u8) -> u8 + 'a>) -> u8 { f(&5)(1) }
async fn h(r: Ref<'_>, s: &str, f: &dyn Fn(Ref) -> u8) -> usize { s.len() + f(r) as usize }
fn one(d: Box<dyn Fn() -> u8 + Send + 'static>) -> u8 { d() }
fn run<F: Future>(f: F) -> F::Output {
    let mut f = std::pin::pin!(f);
    let mut c = std::task::Context::from_waker(std::task::Waker::noop());
    loop { if let std::task::Poll::Ready(x) = f.as_mut().poll(&mut c) { return x; } }
}
fn main() {
    println!("{} {} {} {}", a(|x| x), b(|x, _| x), c(|r| r), d(vec![1u8, 2]));
    println!("{}", lends(8));
    println!("{} {} {}", e(|x| x), g(&|x| Box::new(move |y| *x + y)), one(Box::new(|| 7)));
    println!("{}", run(h(Ref(&1), "abc", &|r| *r.0)));
    println!("{} {} {} {} {}", A.f(&1), A::g(&1, &2), A::h(&3), A.e(&4), A::N);
}
