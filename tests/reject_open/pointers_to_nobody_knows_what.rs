fn a() {
    let x = 0;
    let y = &x as *const _;
    let _ = y.is_null(); //~ ERROR E0282
}
fn b(p: *const u32) {
    let _a: i32 = unsafe { (p as *const _).read() }; //~ ERROR E0282
}
fn main() {
    let x = 5u8;
    let p = &x as *const _;
    let _q: *const u8 = p;
    assert!(!p.is_null());
}
