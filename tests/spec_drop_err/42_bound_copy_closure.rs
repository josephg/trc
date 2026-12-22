// E0277: a closure that owns such a value does not either
struct D(i64);
impl Drop for D {
    fn drop(&mut self) {}
}
fn f<T: Copy>(_x: T) {}
fn main() {
    let d = D(1);
    f(move || {
        let _e = &d;
    });
}
