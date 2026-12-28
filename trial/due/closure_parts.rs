// From dropfuzz, seeds 33, 61, 80: a closure that is called once and takes two parts of one variable.
use lab::*; struct D(u8); impl Drop for D { fn drop(&mut self) { show!("drop", self.0); tick(); } } fn mk(n: u8) -> D { tick(); D(n) }
struct G { x: D, n: u8, y: D } struct P { a: D, b: D } fn yes(n: u8) -> bool { tick(); n > 1 }
fn both(v: G) -> P { let f = || P { a: v.x, b: v.y }; f() }
fn between(v: G) -> G { let f = || G { x: v.x, n: 9, y: { mk(5); v.y } }; f() }
fn one(v: G) -> P { let f = || P { a: v.y, b: mk(6) }; f() }
fn some(v: G, n: u8) -> P { let f = || { if yes(n) { let _z = v.x; } P { a: v.y, b: mk(7) } }; f() }
fn moved(v: G) -> P { let f = move || P { a: v.x, b: v.y }; f() }
fn main() {
    let p = both(G { x: mk(1), n: 0, y: mk(2) }); show!(p.a.0, p.b.0);
    let p = between(G { x: mk(11), n: 0, y: mk(12) }); show!(p.x.0, p.n, p.y.0);
    let p = one(G { x: mk(21), n: 0, y: mk(22) }); show!(p.a.0, p.b.0);
    for n in 1..3 { let p = some(G { x: mk(31), n: 0, y: mk(32) }, n); show!(p.a.0, p.b.0); }
    let p = moved(G { x: mk(41), n: 0, y: mk(42) }); show!(p.a.0, p.b.0);
}
