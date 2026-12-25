// A closure that changes what a raw pointer leads to borrows the pointer only to read it: others may do the same meanwhile.
struct K { a: i32, b: i32 }
impl K {
    fn add(&mut self, n: i32) { self.b += n; }
    fn sum(&self) -> i32 { self.a + self.b }
}
struct Holder { p: *mut K }

fn main() {
    let mut k = K { a: 1, b: 2 };
    let p = &raw mut k;
    let h = Holder { p };
    let set = |a: i32| unsafe { *p = K { a, b: 5 } };
    let field = |b: i32| unsafe { (*p).b += b };
    let method = |n: i32| unsafe { (*h.p).add(n) };
    let lent = |n: i32| { let a = unsafe { &mut (*h.p).a }; *a += n; };
    let sum = || unsafe { (*p).sum() + (*h.p).a };
    set(3);
    assert!(sum() == 11);
    field(10);
    method(100);
    lent(1000);
    assert!(sum() == 3 + 1000 + 115 + 1003);
    // The same behind a `&mut`.
    let mut h = Holder { p };
    let t = &mut h;
    let zero = || unsafe { (*t.p).a = 0 };
    let q = t.p;
    zero();
    assert!(q == p && sum() == 115);
}
