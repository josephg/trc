// E0506
// The closure changes something of its own, so the pointer is not behind a `&` in it.
fn main() {
    let mut m = (1, 2);
    let p = &raw mut m;
    let mut n = 0;
    let mut c = move || {
        n += 1;
        let r = &p;
        unsafe { *p = (n, 4); } //~ ERROR
        unsafe { (**r).0 }
    };
    c();
}
