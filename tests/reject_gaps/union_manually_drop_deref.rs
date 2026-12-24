use std::mem::ManuallyDrop;
struct P(Vec<u8>);
union U { a: ManuallyDrop<P>, b: u8 }
fn main() {
    let mut u = U { b: 1 };
    unsafe { u.a.0 = vec![1]; }
}
