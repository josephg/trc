// What may be taken out of a place that keeps its value, and what of an array.
#![allow(dead_code, unused_variables)]
struct N(u8);
#[derive(Clone, Copy)]
struct C(u8);
enum E { P, Q }
struct W { a: N, c: C }
static S: N = N(1);
static A: [W; 2] = [W { a: N(3), c: C(4) }, W { a: N(5), c: C(6) }];
const K: [N; 2] = [N(7), N(8)];
fn eat(n: N) -> u8 { n.0 }
fn first<T>(a: [T; 2]) -> T { let [x, _] = a; x }
fn copy<T: Copy>(a: &[T], i: usize) -> [T; 1] { [a[i]] }
fn opt<T>(a: &Option<T>) -> bool { match *a { Some(_) => true, None => false } }
fn num(e: &E) -> u8 { match *e { E::P => 1, E::Q => 2 } }
fn arg(a: [N; 1], b: (N, [u64; 9]), c: Option<N>) -> u8 { let t = b.0; let [x] = a; t.0 + x.0 + match c { Some(x) => eat(x), None => 0 } }
// Only the fields that are taken move.
struct G<T>(*const T, u8);
impl<T> Clone for G<T> { fn clone(&self) -> Self { G { ..*self } } }
fn update(w: &W) -> W { W { a: N(9), ..*w } }
impl N { fn me(self) -> N { self } }
fn main() {
    // An element that was looked at, then the array taken apart.
    let v = [N(1), N(2)]; let r = &v[0]; assert!(r.0 == 1); let [a, b] = v; assert!(eat(a) == 1 && eat(b) == 2);
    let v = [[N(1), N(2)], [N(3), N(4)]]; assert!(v[0][1].0 == 2); let [[_, b], c] = v; assert!(eat(b) == 2 && c[1].0 == 4);
    let v = [N(9)]; assert!(v[0].0 == 9); match v { [x] => assert!(eat(x) == 9) }
    let mut v = [N(1), N(2)]; v[0] = N(3); let w = v; assert!(w[0].0 == 3);
    let mut i = 0; let v = [N(1), N(2)]; let x = loop { let r = &v[i]; if r.0 == 2 { break r.0; } i += 1; }; assert!(x == 2);
    let v = [W { a: N(1), c: C(2) }]; let c = v[0].c; let j = 0; assert!(c.0 == 2 && v[j].c.0 == 2);
    let v = [E::P, E::Q]; assert!(num(&v[0]) == 1 && match v[1] { E::P => 1, E::Q => 2 } == 2);
    let mut v = [Some(N(1)), None]; let t = v[0].take(); assert!(opt(&t) && !opt(&v[0]));
    // Statics and constants.
    let _ = S; let x = &S; assert!(x.0 == 1 && A[1].a.0 == 5 && A[0].c.0 == 4 && match S { N(n) => n } == 1);
    assert!(eat(first(K)) == 7 && K[1].0 == 8 && copy(&[C(1), C(2)], 1)[0].0 == 2);
    let p: &'static N = &K[1]; let q = &[N(1), N(2)][1]; let r = &[N(3), N(4)][0].0; assert!(p.0 == 8 && q.0 == 2 && *r == 3);
    let l = [W { a: N(1), c: C(2) }]; let u = W { a: N(3), ..l[0] }; let t = W { a: N(3), ..A[1] };
    assert!(update(&u).c.0 == 2 && t.c.0 == 6 && l[0].a.0 == 1 && G(&u, 7).clone().1 == 7);
    // Behind pointers.
    let t = &(N(1), 2); let &(_, y) = t; let (ref x, z) = *t; assert!(y == 2 && z == 2 && x.0 == 1);
    let n = N(5); let p = &raw const n; unsafe { assert!((*p).0 == 5 && eat(p.read()) == 5); }
    assert!(arg([N(1)], (N(2), [0; 9]), Some(N(3))) == 6 && eat(N(4).me()) == 4);
    let c = || n; assert!(c().0 == 5);
    let c = |a: [N; 1]| { let [x] = a; x }; assert!(c([N(6)]).0 == 6);
}
