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
fn main() { a(); b(true); }
