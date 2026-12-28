// Functions in the scope of `names::all` in `src/lib.rs`, for `verdicts`: core has the name, but only for crates that name its feature.
fn constant() {
    let d: Duration = Duration::MILLISECOND; //~ E0658
}
fn method() {
    let n: u16 = 5u8.widen(); //~ E0658
}
fn path() {
    let f: fn(u8) -> u16 = u8::widen; //~ E0658
}
fn stable() {
    let d: Duration = Duration::ZERO;
}
