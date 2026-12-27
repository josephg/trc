enum E { A, B(u8), C { x: u8, y: u8 } }
fn f(e: E, o: Option<u8>, r: &E) {
    let Some(x) = o;
    let E::A = e;
    let 5 = 6;
}
fn g(Some(x): Option<u8>) {}
fn main() {}
