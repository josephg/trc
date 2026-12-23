// What may be done with statics that need drop: everything but moving out of them.
static mut N: u32 = 0;
struct D(i32); impl Drop for D { fn drop(&mut self) { unsafe { N += 1; } } }
struct S { a: D, b: [D; 2], c: i32 }
static X: S = S { a: D(1), b: [D(2), D(3)], c: 4 }; static O: Option<D> = None; static mut M: S = S { a: D(5), b: [D(6), D(7)], c: 8 };
const K: S = S { a: D(1), b: [D(2), D(3)], c: 4 };
fn main() {
    let S { ref a, .. } = X; let S { c, .. } = X; let _ = X; let _ = X.a; let n = X.c;
    match O { Some(_) => {} None => {} } match &O { Some(d) => drop(d), None => {} }
    let k = &X.b[1]; assert!(a.0 == 1 && c == 4 && n == 4 && k.0 == 3);
    unsafe { assert!(N == 0); M.a = D(9); assert!(N == 1); let z = std::mem::replace(&mut *(&raw mut M.a), D(2)); assert!(z.0 == 9); }
    let x = K.a; assert!(x.0 == 1);
}
