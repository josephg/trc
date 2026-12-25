// Tuples and structs whose last field is a parameter that may have no size: read, measured, changed, dropped, captured.
use std::mem::{size_of_val as v, align_of_val as al};
struct D(&'static str); impl Drop for D { fn drop(&mut self) { println!("drop {}", self.0); } }
struct S<A, T: ?Sized> { a: A, t: T }
struct N<A, T: ?Sized> { a: A, t: S<u16, T> }
trait Say { fn say(&self) -> String; }
impl Say for u32 { fn say(&self) -> String { format!("u32 {self}") } }
impl Say for str { fn say(&self) -> String { format!("str {self}") } }
impl Say for [u64] { fn say(&self) -> String { format!("words {self:?}") } }
impl Say for D { fn say(&self) -> String { format!("D {}", self.0) } }
impl Say for dyn Fn() -> u8 { fn say(&self) -> String { format!("fn {}", self()) } }
fn tup<T: ?Sized + Say>(s: &(u8, T)) -> String { format!("{} {} {} {}", s.0, s.1.say(), v(s), al(s)) }
fn tup3<T: ?Sized + Say>(s: &(u8, u32, T)) -> String { format!("{} {} {} {} {}", s.0, s.1, s.2.say(), v(s), al(s)) }
fn nested<T: ?Sized + Say>(s: &(u8, (u16, T))) -> String { let (a, (b, c)) = s; format!("{a} {b} {} {} {}", c.say(), v(s), v(&s.1)) }
fn st<A: Copy + Into<u64>, T: ?Sized + Say>(s: &S<A, T>) -> String { format!("{} {} {} {}", s.a.into(), s.t.say(), v(s), al(s)) }
fn ne<T: ?Sized + Say>(s: &N<u8, T>) -> String { let N { a, t: S { a: b, t } } = s; format!("{a} {b} {} {} {} {}", t.say(), v(s), v(&s.t), v(&s.t.t)) }
fn ts<T: ?Sized + Say>(s: &S<u8, (u8, T)>) -> String { format!("{} {} {} {}", s.a, s.t.0, s.t.1.say(), v(s)) }
fn clo<'a, T: ?Sized + Say>(s: &'a (u8, T)) -> impl Fn() -> String + use<'a, T> { || format!("{}{}", s.0, s.1.say()) }
fn clo1<'a, T: ?Sized + Say>(s: &'a (u8, T)) -> Box<dyn Fn() -> String + 'a> { Box::new(|| s.1.say()) }
fn clo2<'a, T: ?Sized + Say>(s: &'a mut S<u8, T>) -> impl FnMut() -> String + use<'a, T> { || { s.a += 1; format!("{}{}", s.a, s.t.say()) } }
fn part<T: ?Sized>(s: &(u8, T)) -> &T { &s.1 }
fn mutt<T: ?Sized>(s: &mut (u8, T), f: fn(&mut T)) -> &mut T { s.0 += 1; f(&mut s.1); &mut s.1 }
fn drp<T: ?Sized + Say>(s: Box<S<D, T>>) -> usize { let n = v(&*s); println!("{}", s.t.say()); n }
fn drpt<T: ?Sized + Say>(s: Box<(D, T)>) -> usize { let n = v(&*s); println!("{}", s.1.say()); n }
fn main() {
    println!("{} | {} | {}", tup(&(1, 7u32)), tup3(&(1, 2, 7u32)), nested(&(1, (2, 7u32))));
    println!("{}", tup(&(1, D("x"))));
    let a: &S<u8, [u64]> = &S { a: 3, t: [1, 2, 3] }; println!("{} {}", v(a), st(a));
    let k = 9; let f = move || k; let b: &S<u32, dyn Fn() -> u8> = &S { a: 3, t: f }; println!("{} {}", v(b), st(b));
    let c: &N<u8, [u64]> = &N { a: 1, t: S { a: 2, t: [5, 6] } }; println!("{} {}", v(c), ne(c));
    println!("{}", ne(&N { a: 1, t: S { a: 2, t: 8u32 } }));
    println!("{}", ts(&S { a: 1, t: (4, 8u32) }));
    println!("{} {}", clo(&(4, 5u32))(), clo1(&(4, 5u32))());
    let mut m = S { a: 1u8, t: [1u64, 2] }; { let m: &mut S<u8, [u64]> = &mut m; let mut f = clo2(m); println!("{} {}", f(), f()); }
    println!("{}", part(&(1, 5u8))); let mut t = (1, 6u32); *mutt(&mut t, |x| *x += 1) += 5; println!("{t:?}");
    let x: Box<S<D, [u64]>> = Box::new(S { a: D("head"), t: [1, 2] }); println!("{}", drp(x));
    println!("{}", drp(Box::new(S { a: D("head"), t: D("tail") }))); println!("{}", drpt(Box::new((D("one"), D("two")))));
}
