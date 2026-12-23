// Bodies with drops that are taken in: the order of drops, flags, what moves, fields, variants, loops and early returns stay.
static mut LOG: Vec<u32> = Vec::new();
fn log(n: u32) { unsafe { (*(&raw mut LOG)).push(n); } }
fn show(what: &str) { println!("{what}: {:?}", std::mem::take(unsafe { &mut *(&raw mut LOG) })); }
struct D(u32); impl Drop for D { fn drop(&mut self) { log(self.0); } }
struct Two { a: D, n: u32, b: D }
enum E { A(D), B(u32), C { x: D, y: D } }
struct Quiet<T> { v: T } impl<T> Quiet<T> { fn new(v: T) -> Self { Quiet { v } } fn get(self) -> T { self.v } fn see(&self) -> &T { &self.v } }
fn pass(d: D) -> D { d }
fn eat(d: D) { log(d.0 + 1000); }
fn new(n: u32) -> D { D(n) }
fn swap(t: Two) -> Two { Two { a: t.b, n: t.n + 1, b: t.a } }
fn part(t: Two) -> D { log(t.n); t.a }
fn some(n: u32) -> Option<D> { if n % 2 == 0 { Some(D(n)) } else { None } }
fn pick(n: u32) -> E { match n % 3 { 0 => E::A(D(n)), 1 => E::B(n), _ => E::C { x: D(n), y: D(n + 100) } } }
fn maybe(d: D, go: bool) { if go { eat(d); } log(7); }
fn first(d: D, e: D, n: u32) -> u32 { if n > 2 { return n; } let _f = D(n + 50); if n == 1 { eat(e); return d.0; } 0 }
fn generic<T, F: FnOnce(T) -> u32>(t: T, f: F) -> u32 { let _g = D(500); f(t) }
fn boxed(n: u32) -> Box<D> { Box::new(D(n)) }
fn assign(x: &mut D, n: u32) { *x = D(n); }
fn replace(x: &mut Two, n: u32) -> D { std::mem::replace(&mut x.b, D(n)) }
#[inline(never)] fn all(k: u32) {
    { let d = pass(new(k)); log(d.0 + 1); } show("pass");
    { eat(pass(new(k + 1))); log(1); } show("eat");
    { let t = swap(Two { a: D(k), n: 5, b: D(k + 1) }); log(t.n); let d = part(t); log(d.0 + 2000); } show("fields");
    for i in 0..4 { let o = some(k + i); if let Some(d) = &o { log(d.0 + 10); } } show("option");
    for i in 0..4 { match pick(k + i) { E::A(d) => eat(d), E::B(n) => log(n), E::C { x, .. } => log(x.0 + 1) } } show("enum");
    for i in 0..3 { let e = pick(k + i); if i == 1 { continue; } if let E::C { y, .. } = e { log(y.0); } } show("continue");
    for i in 0..4 { let d = D(k + i); maybe(d, i % 2 == 0); log(first(D(i + 200), D(i + 300), i)); } show("flags");
    log(generic(D(k), |d| d.0 + 1)); log(generic((D(k), 3), |(_, n)| n)); show("closures");
    { let b = boxed(k); log(b.0); let d = *boxed(k + 1); log(d.0); } show("box");
    { let mut d = D(1); for i in 0..3 { assign(&mut d, i + 10); } let mut t = Two { a: D(1), n: 0, b: D(2) }; let o = replace(&mut t, k); log(o.0 + 1); } show("assign");
    { let q = Quiet::new(D(k)); log(q.see().0 + 3); let d = q.get(); log(d.0 + 4); let _u = Quiet::new(3u32).get(); } show("generic");
    { let mut v = vec![]; for i in 0..3 { v.push(D(i)); } let d = v.pop(); v.insert(0, D(9)); drop(d); v.retain(|d| d.0 != 0); } show("vec");
    { let s = std::rc::Rc::new(D(k)); let t = s.clone(); drop(s); log(8); drop(t); } show("rc");
    { let x; let y = D(1); if k > 3 { x = D(2); log(x.0 + 20); } else { drop(y); } } show("late");
}
fn main() { all(2); all(7); }
