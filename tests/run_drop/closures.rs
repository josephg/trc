// Who drops what a closure holds: the closure, its caller, or nobody because it was moved on.
extern "C" { fn putchar(c: i32) -> i32; }
fn w(s: &str) { let mut i = 0; while i < s.len() { unsafe { putchar(s.as_bytes()[i] as i32); } i += 1; } }
fn num(n: i32) { if n >= 10 { num(n / 10); } unsafe { putchar(48 + n % 10); } }
fn say(n: i32) { w("."); num(n); w(" "); }
struct D(i32);
impl Drop for D { fn drop(&mut self) { num(self.0); w(" "); } }
struct P { a: D, b: D }
struct O { d: D, n: i32 }
impl Drop for O { fn drop(&mut self) { w("O"); num(self.d.0); w(" "); } }
struct Q { o: O, p: P }
fn once<F: FnOnce()>(f: F) { w("< "); f(); w("> "); }
fn mutably<F: FnMut()>(mut f: F) { w("< "); f(); f(); w("> "); }
fn shared<F: Fn()>(f: F) { w("< "); f(); f(); w("> "); }
fn never<F: FnOnce()>(_f: F) { w("never "); }
fn maybe<F: FnOnce()>(f: F, c: bool) { let _l = D(50); if c { f(); } w("> "); }
fn arg<F: FnOnce(D) -> D>(f: F, c: bool) { let _r = f(if c { return; } else { D(51) }); w("> "); }
fn make<T, F: Fn(i32) -> T>(f: F) -> (T, T) { (f(1), f(2)) }
fn hold<F: FnMut() -> i32>(f: F) -> (F, D) { (f, D(52)) }
fn order<F: FnOnce(i32) -> i32>(x: D, f: F, y: D) -> i32 { let n = f(x.0); n + y.0 }
fn apply<A, B, F: FnOnce(A) -> B>(a: A, f: F) -> B { f(a) }
struct Lazy<F: FnOnce() -> D> { f: F, tag: D }
impl<F: FnOnce() -> D> Lazy<F> { fn force(self) -> D { w("force "); (self.f)() } }
fn early(c: bool) { let a = D(1); let b = D(2); arg(move |x| { let _y = &b; if a.0 == 1 { return x; } a }, c); }
fn leave(c: bool) -> i32 { let a = D(3); order(D(4), |n| { let _a = a; n }, if c { return 9; } else { D(5) }) }
fn yes() -> bool { true }
fn main() {
    let c = yes();
    { let a = D(1); once(|| say(a.0)); w("| "); once(|| { let _a = a; w("in "); }); w("| "); } w("\n");
    { let a = D(1); once(move || say(a.0)); w("| "); let b = D(2); mutably(move || say(b.0)); w("| "); let e = D(3); shared(move || say(e.0)); w("| "); } w("\n");
    { let a = D(1); never(|| { let _a = a; }); w("| "); let b = D(2); never(move || say(b.0)); w("| "); } w("\n");
    { let a = D(1); let b = D(2); let f = || { let _x = a; say(b.0); }; maybe(f, c); w("| "); let e = D(3); maybe(|| { let _e = e; }, !c); w("| "); } w("\n");
    { let p = P { a: D(1), b: D(2) }; let f = || { let _b = p.b; w("in "); }; w("| "); f(); w("| "); } w("\n");
    { let p = P { a: D(1), b: D(2) }; let f = move || say(p.b.0 + p.a.0); f(); f(); w("| "); } w("\n");
    { let o = O { d: D(1), n: 2 }; let f = move || say(o.n); f(); w("| "); } w("\n");
    { let o = O { d: D(1), n: 2 }; let f = move || say(o.d.0); w("| "); f(); let _g = f; w("| "); } w("\n");
    { let q = Q { o: O { d: D(1), n: 2 }, p: P { a: D(3), b: D(4) } }; let f = move || { say(q.o.n); let _r = &q.o.d; let _b = q.p.b; }; w("| "); f(); w("| "); } w("\n");
    { let (x, y) = make(|i| D(i)); say(x.0 + y.0); let _t = make(D); w("| "); } w("\n");
    { let a = D(1); let mut n = 0; let (mut f, _d) = hold(move || { n += a.0; n }); say(f()); say(f()); w("| "); } w("\n");
    { let mut a = D(1); let mut f = || a = D(a.0 + 1); f(); f(); w("| "); say(a.0); } w("\n");
    { early(c); w("| "); early(!c); } w("\n");
    { say(leave(!c)); w("| "); } w("\n");
    { let a = D(1); let l = Lazy { f: move || { say(a.0); a }, tag: D(2) }; let _r = l.force(); w("| "); let b = D(3); let _l = Lazy { f: || b, tag: D(4) }; w("| "); } w("\n");
    { let r = apply(D(1), |x| apply(D(2), move |y| { let _z = &x; y })); w("| "); say(r.0); } w("\n");
    { let a = D(1); let f = move || { let g = move || say(a.0); g(); g(); w("g "); }; f(); w("| "); } w("\n");
    { let p = (P { a: D(1), b: D(2) }, D(3)); let f = || { let g = || { let _x = p.0.a; w("g "); }; g(); say(p.1.0); }; f(); w("| "); let _r = &p.0.b; } w("\n");
    { let a = D(1); (move || say(a.0))(); w("| "); let b = D(2); (|| { let _b = b; })(); w("| "); } w("\n");
    { let mut i = 0; while i < 3 { let a = D(i); let f = move || a; if i == 1 { i += 1; w("skip "); continue; } let _x = f(); w("; "); i += 1; } } w("\n");
    { let a = D(1); let f = |c: bool| { let l = D(8); if c { return a; } l }; let _x = f(c); w("| "); } w("\n");
    { let mut p = P { a: D(1), b: D(2) }; let f = move || { p.a = D(3); w("set "); let _b = p.b; p.b = D(4); w("set "); }; w("| "); f(); w("| "); } w("\n");
}
