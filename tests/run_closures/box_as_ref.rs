// `&e.l` of a box, where a reference to what is in it is wanted, only reads: such a closure is an `Fn` and needs no `mut`.
struct X(u8);
struct E { l: Box<X>, m: Box<Box<X>>, v: Vec<u8>, s: String }
fn f(x: &X) -> usize { x.0 as usize }
fn w(x: &mut X) { x.0 += 1; }
fn is<F: Fn() -> usize>(f: &F) -> usize { f() }
fn part(e: &E) -> usize {
    let go = || f(&e.l) + f(&e.m) + (&e.v as &[u8]).len() + (&e.s as &str).len();
    is(&go) + go()
}
fn whole(e: E) -> usize {
    let go = || { let x: &X = &e.l; f(x) + f(&e.m) };
    let n = is(&go) + go();
    n + f(&e.l)
}
fn main() {
    let mut e = E { l: Box::new(X(1)), m: Box::new(Box::new(X(20))), v: vec![1, 2, 3], s: String::from("four") };
    println!("{}", part(&e));
    let mut up = || { w(&mut e.l); w(&mut e.m); };
    up(); up();
    println!("{}", part(&e));
    println!("{}", whole(e));
}
