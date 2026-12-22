struct N<T>(T);
fn none<T>() -> i64 {
    core::mem::size_of::<T>() as i64
}
fn main() {
    let f = none;
    f();
}
