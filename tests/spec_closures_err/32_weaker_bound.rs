// E0277: in a generic fn, FnMut is not enough where Fn is needed
fn call<F: Fn() -> i64>(f: F) -> i64 {
    f()
}
fn pass<F: FnMut() -> i64>(f: F) -> i64 {
    call(f)
}
fn main() {}
