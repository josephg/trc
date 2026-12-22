// E0308: the fields that are left count, not those in the source
struct T(#[cfg(off)] i32, bool);
fn main() {
    let _t = T(1); //~
}
