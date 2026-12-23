// `<_>::f()` is of the only trait in scope that has `f`; `..` alone as the argument of a macro stays one expression.
fn f() -> String { <_>::from("x") }
macro_rules! full { ($r:expr) => { $r.clone() } }
fn main() {
    let x: u8 = <_>::default(); let v: Vec<u8> = <_>::from_iter([1, 2]);
    assert_eq!((x, f().as_str(), &v[..]), (0, "x", &[1u8, 2][..]));
    assert_eq!([1, 2].get(full!(..)), Some(&[1, 2][..]));
}
