// Edition 2024: `let` in chains; what an `if let` leaves is dropped before `else`; what the tail of a block leaves goes before its variables. The same fns in a
// crate of edition 2021 have the old order. (The options after `;` go to both compilers.)
//@ d.rs
static mut LOG: u64 = 0;
pub struct D(pub u64); impl Drop for D { fn drop(&mut self) { unsafe { LOG = LOG * 10 + self.0; } } }
pub fn log() -> i64 { unsafe { let x = LOG; LOG = 0; x as i64 } }
pub fn some(n: u64) -> Option<D> { if n == 0 { None } else { Some(D(n)) } }
impl D { pub fn get(&self, n: u64) -> Option<D> { some(n) } pub fn is(&self, b: bool) -> bool { b } pub fn n(&self) -> Option<u64> { if self.0 == 0 { None } else { Some(self.0) } } pub fn v(&self) -> u64 { self.0 } pub fn me(&self) -> &D { self } pub fn mk(&self, n: u64) -> D { D(n) } }
//@ old.rs: d io
use d::*;
fn say(n: impl Say) { n.say(); } trait Say { fn say(self); } impl Say for u64 { fn say(self) { io::n(self as i64); } } impl Say for i64 { fn say(self) { io::n(self); } }
pub fn plain(n: u64) -> u64 { let _g = D(1); if let Some(x) = D(8).get(n) { x.0 } else { let _k = D(3); 0 } }
fn a() -> u64 { let _x = D(1); D(2).v() }
fn b() -> D { let _x = D(1); D(2).mk(3) }
fn c(p: D) -> u64 { let _x = D(1); p.0 + D(2).me().me().0 }
fn d(n: u64) -> u64 { let _x = D(1); match D(2).v() + n { 2 => { let _y = D(4); D(5).v() } k => { let _z = D(6); k + D(7).v() } } }
fn e(n: u64) -> u64 { let _x = D(1); let r = { let _y = D(2); D(3).v() + { let _z = D(4); D(5).v() } } + D(6).v(); if n == 1 { return D(7).v() + { let _w = D(8); D(9).v() }; } r }
fn f() -> u64 { let _x = D(1); let r = { &D(2) }; let s = { let _y = D(3); &D(4) }; r.0 + s.0 }
fn g(n: u64) -> u64 { let mut i = 0; loop { let _x = D(1); i += D(2).v() + { let _q = D(3); if i > n { break D(4).v() } else { D(5).v() } }; } }
fn h() -> (D, u64) { let _x = D(1); (D(2), D(3).v()) }
fn k() -> u64 { let _x = D(1); let c = |n: u64| { let _y = D(2); D(n).v() }; c(3) + unsafe { let _u = D(6); D(4).v() } }
pub fn tails() {
    say(a()); say(log()); { let d = b(); say(d.0); } say(log()); say(c(D(9))); say(log()); say(d(0)); say(log()); say(d(1)); say(log()); say(e(0)); say(log()); say(e(1)); say(log());
    say(f()); say(log()); say(g(1)); say(log()); { let x = h(); say(x.1); } say(log()); say(k()); say(log());
}
//@ new.rs: d io; --edition 2024
use d::*;
fn say(n: impl Say) { n.say(); } trait Say { fn say(self); } impl Say for u64 { fn say(self) { io::n(self as i64); } } impl Say for i64 { fn say(self) { io::n(self); } }
pub fn plain(n: u64) -> u64 { let _g = D(1); if let Some(x) = D(8).get(n) { x.0 } else { let _k = D(3); 0 } }
fn a() -> u64 { let _x = D(1); D(2).v() }
fn b() -> D { let _x = D(1); D(2).mk(3) }
fn c(p: D) -> u64 { let _x = D(1); p.0 + D(2).me().me().0 }
fn d(n: u64) -> u64 { let _x = D(1); match D(2).v() + n { 2 => { let _y = D(4); D(5).v() } k => { let _z = D(6); k + D(7).v() } } }
fn e(n: u64) -> u64 { let _x = D(1); let r = { let _y = D(2); D(3).v() + { let _z = D(4); D(5).v() } } + D(6).v(); if n == 1 { return D(7).v() + { let _w = D(8); D(9).v() }; } r }
fn f() -> u64 { let _x = D(1); let r = { &D(2) }; let s = { let _y = D(3); &D(4) }; r.0 + s.0 }
fn g(n: u64) -> u64 { let mut i = 0; loop { let _x = D(1); i += D(2).v() + { let _q = D(3); if i > n { break D(4).v() } else { D(5).v() } }; } }
fn h() -> (D, u64) { let _x = D(1); (D(2), D(3).v()) }
fn k() -> u64 { let _x = D(1); let c = |n: u64| { let _y = D(2); D(n).v() }; c(3) + unsafe { let _u = D(6); D(4).v() } }
pub fn tails() {
    say(a()); say(log()); { let d = b(); say(d.0); } say(log()); say(c(D(9))); say(log()); say(d(0)); say(log()); say(d(1)); say(log()); say(e(0)); say(log()); say(e(1)); say(log());
    say(f()); say(log()); say(g(1)); say(log()); { let x = h(); say(x.1); } say(log()); say(k()); say(log());
}
//@ main.rs: d old new io; --edition 2024
use d::*;
fn say(n: impl Say) { n.say(); } trait Say { fn say(self); } impl Say for u64 { fn say(self) { io::n(self as i64); } } impl Say for i64 { fn say(self) { io::n(self); } }
fn a(n: u64) -> u64 { if let Some(x) = D(8).get(n) && D(7).is(n != 2) && let Some(y) = D(6).get(n - 1) { let _z = D(5); x.0 + y.0 } else if n == 2 && let Some(_) = some(4) { let _l = D(9); 100 } else { let _k = D(3); 200 } }
fn b(n: u64) -> u64 { if D(1).is(true) && n > 1 && let v = D(2) && v.is(n > 2) { v.0 } else { D(4).0 } }
fn c(mut n: u64) -> u64 { let mut s = 0; while let Some(x) = D(9).get(n) && x.0 > 1 && let Some(y) = D(n).n() { n -= 1; if y == 5 { continue; } if y == 3 { break; } s += y; } s }
fn d(n: u64) -> u64 { let o = some(n); let _g = D(1); if n != 1 && let Some(p) = o && p.0 > 2 { p.0 } else { log() as u64 + 1 } }
fn e(n: u64) -> u64 { if let Some(x) = D(8).get(n) { x.0 } else { let _k = D(3); 0 } }
fn f(n: u64) -> Option<u64> { let r = if let x = n && let y = x + 1 && (y > 3 || x == 0) && let Some(z) = some(y) { if z.0 == 6 { return None; } z.0 } else { return Some(7) }; Some(r) }
fn main() {
    for n in 0..8 { say(a(if n == 0 { 1 } else { n })); say(log()); say(b(n)); say(log()); say(c(n)); say(log()); say(d(n)); say(log()); say(e(n)); say(log()); say(f(n).unwrap_or(77)); say(log()); }
    for n in 0..2 { say(old::plain(n)); say(log()); say(new::plain(n)); say(log()); }
    old::tails(); new::tails();
}
//@ expected
200
76183
4
14
0
9
1
1
0
83
1
1
200
76183
4
14
0
19
1
11
1
18
7
0
100
72894
4
124
2
22919
3
1
2
28
7
0
5
752638
2
12
0
339
3
31
3
38
4
4
7
753648
2
12
4
449339
4
41
4
48
5
5
9
754658
2
12
4
559449339
5
51
5
58
77
6
11
755668
2
12
10
669559449339
6
61
6
68
7
7
13
756678
2
12
17
779669559449339
7
71
7
78
8
8
0
318
0
831
1
118
1
181
2
12
3
123
11
129
5
4512
10
6712
14
426531
16
426538971
6
3421
4
53214321
3
132
7
23614
2
21
3
213
11
219
5
5421
10
7621
14
543261
16
543269871
6
3421
4
53214321
3
312
7
32461
