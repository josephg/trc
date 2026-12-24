// Fields are missing: the struct literal is blamed where it begins.
struct S { a: u32, b: u32 }
fn main() {
    let _ = S { //~ ERROR
        a: 1,
    };
}
