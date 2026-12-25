// With many values due, all `?` and `return` of a fn share one chain of drops behind the body (`tails.rs`): each comes in where it belongs, and what was
// moved on one way only is dropped just on the others.
use std::cell::{Cell, RefCell};
thread_local! { static LOG: RefCell<Vec<i32>> = RefCell::new(vec![]); static LEFT: Cell<i32> = Cell::new(0); }
struct D(i32);
impl Drop for D { fn drop(&mut self) { LOG.with(|l| l.borrow_mut().push(self.0)); } }
fn fails() -> bool { LEFT.with(|l| { l.set(l.get() - 1); l.get() == 0 }) }
fn make(n: i32) -> Option<D> { if fails() { None } else { Some(D(n)) } }

/// A variable for each name, made one after the other; the first one is moved in between if `c`.
macro_rules! body {
    ($make:ident, $c:expr; $first:ident $($a:ident)*; $($b:ident)*) => {
        let mut n = 0;
        let $first = $make!(n);
        $(n += 1; let $a = $make!(n);)*
        if $c { drop($first); }
        $(n += 1; let $b = $make!(n);)*
    };
}
macro_rules! names { ($go:ident, $c:expr) => { body!($go, $c; a0 a1 a2 a3 a4 a5 a6 a7 a8 a9 b0 b1 b2 b3 b4 b5 b6 b7 b8 b9 c0 c1 c2 c3 c4 c5 c6 c7 c8 c9 d0 d1 d2 d3 d4; e0 e1 e2 e3 e4 e5 e6 e7 e8 e9) } }
const FIRST: i32 = 35;
const ALL: i32 = 45;

macro_rules! question { ($n:expr) => { make($n)? } }
macro_rules! give { ($n:expr) => { if fails() { return $n } else { D($n) } } }
macro_rules! text { ($n:expr) => { if fails() { return if $n % 2 == 0 { "even" } else { "odd" } } else { D($n) } } }
macro_rules! float { ($n:expr) => { if fails() { return $n as f64 / 2.0 } else { D($n) } } }
macro_rules! value { ($n:expr) => { if fails() { return (D(100 + $n), $n) } else { D($n) } } }

fn option(c: bool) -> Option<i32> { names!(question, c); Some(-1) }
fn number(c: bool) -> i32 { names!(give, c); -1 }
fn string(c: bool) -> &'static str { names!(text, c); "all" }
fn half(c: bool) -> f64 { names!(float, c); -1.0 }
fn pair(c: bool) -> (D, i32) { names!(value, c); (D(99), -1) }
fn closure(c: bool) -> Option<i32> { let x = D(50); let f = || -> Option<i32> { let _x = &x; names!(question, c); Some(-1) }; f() }
fn generic<T>(c: bool, make: impl Fn(i32) -> Option<T>) -> Option<i32> { names!(question, c); Some(-1) }

/// `fail`: the number of the value that is not made, or `ALL`. Gives what must have been dropped.
fn expected(fail: i32, c: bool) -> Vec<i32> {
    let moved = c && fail >= FIRST;
    let mut l = if moved { vec![0] } else { vec![] };
    l.extend((moved as i32..fail).rev());
    l
}
fn check<R>(f: fn(bool) -> R, right: impl Fn(R, i32) -> bool, after: impl Fn(i32) -> Vec<i32>) {
    for c in [false, true] {
        for fail in 0..=ALL {
            LEFT.with(|l| l.set(fail + 1));
            assert!(right(f(c), fail), "{fail} {c}");
            let mut want = expected(fail, c);
            want.extend(after(fail));
            assert_eq!(LOG.with(|l| std::mem::take(&mut *l.borrow_mut())), want, "{fail} {c}");
        }
    }
}
fn main() {
    let nothing = |_| vec![];
    check(option, |r, n| r == if n == ALL { Some(-1) } else { None }, nothing);
    check(number, |r, n| r == if n == ALL { -1 } else { n }, nothing);
    check(string, |r, n| r == if n == ALL { "all" } else if n % 2 == 0 { "even" } else { "odd" }, nothing);
    check(half, |r, n| r == if n == ALL { -1.0 } else { n as f64 / 2.0 }, nothing);
    check(pair, |r, n| r.1 == if n == ALL { -1 } else { n }, |n| vec![if n == ALL { 99 } else { 100 + n }]);
    check(closure, |r, n| r == if n == ALL { Some(-1) } else { None }, |_| vec![50]);
    check(|c| generic(c, make), |r, n| r == if n == ALL { Some(-1) } else { None }, nothing);
    LEFT.with(|l| l.set(7));
    assert_eq!(generic(true, |n| if fails() { None } else { Some(n) }), None);
    println!("ok");
}
