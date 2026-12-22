// E0308: a captured variable is assigned a value of another type
fn main() {
    let mut n = 0i64;
    let mut f = || n = true;
    f();
}
