// Calls of a variable: only what they result in counts, the arguments are a matter of where the fn was named.
use std::mem;
fn takes() {
    if false {
        unsafe fn make<T>(_: Option<T>) {}
        let x = None;
        let f = make;
        unsafe { f(x) }
        x.unwrap()
    } else {
        return;
    };
}
fn gives() {
    if false {
        let zeroed = mem::zeroed;
        unsafe { zeroed() }
    } else {
        return;
    };
}
fn main() {
    takes();
    gives();
}
