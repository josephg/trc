// Much is moved, so flags tell a panic what is still there. The flag of a binding says nothing before it is bound, and is old in the next turn of a loop:
// each value must be dropped once, wherever the panic is.
use std::cell::RefCell;
thread_local! { static HERE: RefCell<Vec<u32>> = RefCell::new(vec![]); }
struct D { n: u32 }
#[allow(non_snake_case)]
fn D(n: u32) -> D { HERE.with(|h| h.borrow_mut().push(n)); D { n } }
impl Drop for D {
    fn drop(&mut self) {
        let found = HERE.with(|h| { let mut h = h.borrow_mut(); h.iter().position(|x| *x == self.n).map(|i| h.remove(i)) });
        if found.is_none() { println!("{} is dropped twice", self.n); std::process::exit(1); }
    }
}
enum E { A(D), B(P, u32) }
struct P { a: D, b: D }
fn at(i: u32, end: u32) -> bool { if i == end { panic!(); } i % 2 == 0 }
fn id(d: D) -> D { d }
macro_rules! again { ($a:ident $($x:tt)*) => { $(let _ = $x; $a = id($a);)* } }
fn guards(end: u32) {
    let mut low = D(1);
    let (v1, v2, v3, v4, v5, v6, v7, v8, v9) = (D(2), D(3), D(4), D(5), D(6), D(7), D(8), D(9), D(10));
    let (w1, w2, w3, w4, w5, w6, w7, w8, w9) = (D(12), D(13), D(14), D(15), D(16), D(17), D(18), D(19), D(20));
    let (x1, x2, x3, x4, x5, x6, x7, x8, x9) = (D(22), D(23), D(24), D(25), D(26), D(27), D(28), D(29), D(30));
    let (y1, y2, y3, y4, y5, y6, y7, y8, y9) = (D(32), D(33), D(34), D(35), D(36), D(37), D(38), D(39), D(40));
    again!(low 1 2 3 4 5 6 7 8 9 10 11 12 13 14 15 16 17 18 19 20 21 22 23 24 25 26 27 28 29 30 31 32 33 34 35 36 37 38 39 40 41 42 43 44 45 46 47 48 49 50 51 52 53 54 55 56 57 58 59 60);
    for i in 0..4 {
        let p = P { a: D(100 + i), b: D(104 + i) };
        match E::B(p, i) {
            E::A(mut v) | E::B(P { a: mut v, .. }, _) if at(i, end) => if i != 0 { let l = [v, D(110)]; at(i + 10, end); drop(l); }
            E::A(v) => {}
            E::B(P { a: _, .. }, _) if at(i + 20, end) => {}
            _ => { at(i + 20, end); }
        }
        let late;
        at(i + 30, end);
        if i % 2 == 0 { late = D(120 + i); at(i + 40, end); }
        at(i + 50, end);
    }
    drop((v1, w1, x1, y1, v9, w9, x9, y9));
    at(60, end);
    drop((v2, v3, v4, v5, v6, v7, v8, w2, w3, w4, w5, w6, w7, w8, x2, x3, x4, x5, x6, x7, x8, y2, y3, y4, y5, y6, y7, y8));
    drop(low);
    at(61, end);
}
fn main() {
    std::panic::set_hook(Box::new(|_| {}));
    for i in 0..62 {
        let r = std::panic::catch_unwind(|| guards(i));
        HERE.with(|h| assert!(h.borrow().is_empty(), "{i}: left are {:?}", h.borrow()));
        assert!(r.is_err() || i > 3);
    }
    println!("ok");
}
