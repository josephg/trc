// `==` of an enum without fields borrows, also where moves are tracked.
#[derive(PartialEq, PartialOrd, Debug)] enum O { A, B }
struct S { status: O, v: Vec<i32> }
fn f(v: &S) -> bool { v.status != O::A }
fn g(v: &S, w: &[S]) -> bool { w[0].status == v.status && O::A < v.status && v.status == w[1].status }
fn main() {
    let s = S { status: O::B, v: vec![1] }; let a = O::A; let b = O::B;
    assert!(f(&s) && a != b && a < b && b == s.status && a == O::A && !(b == a));
    let w = vec![s, S { status: O::B, v: vec![] }];
    assert!(g(&w[1], &w) && w[0].v.len() == 1 && w.iter().all(|x| x.status == b));
    assert_eq!(a, O::A); assert_ne!(a, b); drop((a, b)); let (c, s, n) = (O::B, S { status: O::A, v: vec![] }, std::cell::Cell::new(0)); let mut k = || { n.set(n.get() + 1); (s.status == c) as i32 + (c == { n.set(5); O::B }) as i32 + (s.status < c) as i32 }; assert!(k() + k() == 4 && c == O::B && s.v.is_empty());
}
