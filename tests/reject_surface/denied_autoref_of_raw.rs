struct A { b: String }
fn f(a: *const A) -> usize {
    unsafe { (*a).b.len() } //~ ERROR
}
fn main() { f(&A { b: String::new() }); }
