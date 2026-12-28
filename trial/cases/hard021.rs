use lab::*; struct P<A, B> { a: A, b: B }
fn swap<A, B>(p: P<A, B>) -> P<B, A> { P { a: p.b, b: p.a } }
fn main() { let p = swap(swap(P { a: 1, b: "x" })); let _: u16 = p.a; show!(p.a, p.b); }
