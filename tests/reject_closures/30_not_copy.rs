struct T(i64);
fn cp<F: Copy>(_f: F) {}
fn main() {
    let t = T(1);
    cp(move || t.0 + size(&t));
}
fn size(_t: &T) -> i64 {
    0
}
