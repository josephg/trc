struct S(u8, u16);
struct U;
struct N { a: u8 }
type A = S;
type B = U;
type C = N;
type D<T> = Option<T>;
fn main() {
    let s = A(0, 1); //~ ERROR E0423
    match s {
        A(..) => {} //~ ERROR E0532
    }
    let _u = B; //~ ERROR E0423
    let n = C { a: 1 };
    let C { a: _ } = n;
    let _d = D::<u8>::None;
    let _e = D::Some(3);
}
