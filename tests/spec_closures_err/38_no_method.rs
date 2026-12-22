// E0599: closures have no such method
fn main() {
    let f = || 1i64;
    f.call_it();
}
