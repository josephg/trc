//! A block that is a statement has a value: that is told where the value is.
fn a() -> i32 {
    match 1 {
        x => {
            x + 1 //~ ERROR mismatched types
        }
    }
    todo!()
}
fn b(c: bool) -> i32 {
    if c {
        1 //~ ERROR mismatched types
    } else {
        return 2
    }
    3
}
fn main() { a(); b(true); d(); e(); }
fn c() -> i32 { 42 }
fn d() {
    match 3 {
        4 => 1,
        3 => {
            c() //~ ERROR mismatched types
        }
        _ => 2
    }
    let _ = ();
}
fn e() {
    match 3 { //~ ERROR mismatched types
        4 => 1,
        _ => 2
    }
    let _ = ();
}
