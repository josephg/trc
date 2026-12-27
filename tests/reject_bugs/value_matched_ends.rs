// A value without a name ends with the statement, also one that needs no drop: neither what a pattern borrows of it
// nor what a method of a constant gave lasts longer. A constant itself does.
struct N(i32);
fn made() -> N {
    N(1)
}
fn same<T>(t: &T) -> &T {
    t
}
fn of_call() -> i32 {
    let r = match made() { //~ ERROR temporary value dropped while borrowed
        N(ref x) => x,
    };
    *r
}
fn of_if() -> i32 {
    let r = if let N(ref x) = made() { x } else { &2 }; //~ ERROR temporary value dropped while borrowed
    *r
}
fn of_method() -> i32 {
    let r = same(&1.clone()); //~ ERROR temporary value dropped while borrowed
    *r
}
fn of_closure() -> i32 {
    let r = same(&(|| 1)()); //~ ERROR temporary value dropped while borrowed
    *r
}
fn of_lazy_operator() -> bool {
    let r = same(&(false || true)); //~ ERROR temporary value dropped while borrowed
    *r
}
fn main() {
    let a = match 1 {
        ref x => x,
    };
    let b = same(&(1 + 1));
    let N(ref c) = made();
    let d = match made() {
        N(ref x) => *x,
    };
    println!("{a} {b} {c} {d}");
}
