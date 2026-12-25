// E0503
// The raw pointer itself is changed by the closure.
fn main() {
    let mut a = 1;
    let mut p = &raw mut a;
    let mut c = || p = std::ptr::null_mut();
    let q = p; //~ ERROR
    c();
    println!("{:?}", q);
}
