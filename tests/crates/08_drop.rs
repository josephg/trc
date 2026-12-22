//@ a.rs: io
pub struct D(pub i64);
impl Drop for D { fn drop(&mut self) { io::n(self.0); } }
pub struct Two { pub a: D, pub b: D, pub n: i64 }
pub struct Hold<T> { pub t: Option<T>, pub d: D }
pub enum Option<T> { Some(T), None }
impl<T> Option<T> { pub fn take(self) -> Option<T> { match self { Option::Some(x) => Option::Some(x), n => n } } }
pub struct Guard<'a> { n: &'a mut i64 }
impl<'a> Guard<'a> { pub fn new(n: &'a mut i64) -> Self { *n += 1; Guard { n } } }
impl<'a> Drop for Guard<'a> { fn drop(&mut self) { *self.n -= 1; io::s("guard "); io::n(*self.n); } }
pub fn eat<T>(_x: T) { io::s("eat\n"); }
pub fn with<R, F: FnOnce(D) -> R>(f: F) -> R { let _g = D(1); f(D(2)) }
pub struct Gen<T: Say>(pub T); pub trait Say { fn say(&self); } impl<T: Say> Drop for Gen<T> { fn drop(&mut self) { self.0.say(); } }
//@ main.rs: a io
use a::*;
struct Own(D, i64);
impl Drop for Own { fn drop(&mut self) { io::n(-self.1); } }
struct Q; impl Say for Q { fn say(&self) { io::s("Q\n"); } }
fn main() {
    { let _t = Two { a: D(10), b: D(11), n: 0 }; let _o = Own(D(12), 5); }
    let mut h = Hold { t: Option::Some(Own(D(20), 6)), d: D(21) }; let x = h.t.take(); eat(x); io::s("after\n");
    let mut n = 0; { let _g = Guard::new(&mut n); }
    io::n(with(|d| { let r = d.0 + 100; r })); let k = with(|d| d); io::s("kept\n");
    { let _a = [Gen(Q), Gen(Q)]; } let t = Two { a: D(30), b: D(31), n: 1 }; let Two { a, .. } = t; eat(a); io::s("end\n");
    drop1(k);
}
fn drop1<T>(_: T) {}
//@ expected
-5
12
10
11
eat
-6
20
after
guard 0
2
1
102
1
kept
Q
Q
eat
30
end
2
31
21
