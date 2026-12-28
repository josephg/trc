// A variable whose parts were moved is still dropped at its end, for rustc also if nothing is left of it: what its
// type borrows is in use until then.
struct W<'a>(&'a mut i32);
impl Drop for W<'_> {
    fn drop(&mut self) {}
}
struct Pair<'a> {
    name: String,
    w: W<'a>,
}
fn other_part() {
    let mut x = 0;
    let y = Pair { name: String::new(), w: W(&mut x) };
    drop(y.name);
    x = 1; //~ ERROR cannot assign to `x` because it is borrowed
}
fn that_part() {
    let mut x = 0;
    let y = (W(&mut x), 1);
    drop(y.0);
    x = 1; //~ ERROR cannot assign to `x` because it is borrowed
}
fn by_pattern() {
    let mut x = 0;
    let y = Some(W(&mut x));
    if let Some(z) = y {
        drop(z);
        x = 1; //~ ERROR cannot assign to `x` because it is borrowed
    }
}
fn all_at_once() -> i32 {
    let mut x = 0;
    let y = (W(&mut x), 1);
    drop(y);
    x = 1;
    x
}
fn without_drop() -> i32 {
    let mut x = 0;
    let y = (&mut x, String::new());
    drop(y.1);
    x = 1;
    x
}
fn main() {
    other_part();
    that_part();
    by_pattern();
    println!("{} {}", all_at_once(), without_drop());
}
