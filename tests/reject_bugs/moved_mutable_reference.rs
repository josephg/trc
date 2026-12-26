// A `move` closure that only reads through a `&mut` has that `&mut` and is no `Copy`.
struct S<'a> {
    r: &'a mut u32,
    t: (u8, &'a mut u32),
}
fn num(d: &u32) -> u32 {
    *d
}
fn one(d: &mut u32) {
    let c = move || num(d);
    let e = c;
    c(); //~ ERROR borrow of moved value: `c`
    e();
}
fn field(s: S) {
    let c = move || num(s.r);
    let e = c;
    c(); //~ ERROR borrow of moved value: `c`
    e();
}
fn deep(s: S) {
    let c = move || num(s.t.1);
    let e = c;
    c(); //~ ERROR borrow of moved value: `c`
    e();
}
fn main() {}
