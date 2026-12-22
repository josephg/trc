// E0277: a closure with a unique reference is not Copy
fn twice<F: FnMut() + Copy>(mut f: F) {
    f();
}
fn main() {
    let mut n = 0i64;
    let f = || n += 1;
    twice(f);
}
